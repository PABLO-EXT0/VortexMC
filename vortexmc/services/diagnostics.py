"""Redacted diagnostics: a zip the person can attach to a bug report. Built in memory, previewed, then saved on request.

Nothing here is uploaded. Every text goes through `redact_counted` (tokens, keys, e-mails, user names in paths, and the
names of the player profiles); the preview lists each file with how many things were masked, and shows the system
text in full, so what is saved is what was looked at.
"""
from __future__ import annotations

import json
import platform
import sys
import threading
import time
import uuid
import zipfile
from io import BytesIO
from pathlib import Path

from .. import APP_NAME, __version__
from ..core.audit import AuditLog
from ..core.config import microsoft_login_enabled
from ..core.context import AppContext
from ..core.errors import FileSystemError, NotFoundError, ValidationError
from ..core.osutil import total_memory_mb
from ..core.security import redact_counted
from .download_hosts import ALLOWED_HOSTS

MAX_LOG = 1_000_000
TTL = 600


class Diagnostics:
    def __init__(self, ctx: AppContext, game, audit: AuditLog):
        self.ctx, self.game, self.audit = ctx, game, audit
        self._held: dict[str, dict] = {}
        self._lock = threading.Lock()

    def _names(self) -> list[str]:
        try:
            accounts = self.game.accounts.list().get("accounts", [])
        except Exception:
            return []
        out = []
        for a in accounts:
            out += [a.get("name", ""), a.get("uuid", ""), a.get("id", "")]
        return [n for n in out if isinstance(n, str) and len(n) >= 3]

    def _system(self) -> str:
        c = self.ctx
        found, _ = self.game.instances.list()
        lines = [f"{APP_NAME} {__version__}", f"Platform: {sys.platform} ({platform.platform()})", f"Python: {platform.python_version()}",
                 f"Memory: {total_memory_mb()} MB", f"Time: {time.strftime('%Y-%m-%d %H:%M:%S %z')}", "",
                 f"Features: microsoft_login={'on' if microsoft_login_enabled() else 'off'}",
                 f"Keys configured: {', '.join(k for k, v in c.secrets.status().items() if v) or 'none'}",
                 f"Trusted download sites: {', '.join(ALLOWED_HOSTS)}", "", "Java runtimes:"]
        try:
            for j in self.game.java.list():
                lines.append(f"  Java {j.get('major')} ({j.get('arch', '')}, {'managed' if j.get('managed') else 'system'}) {j.get('path', '')}")
        except Exception as e:   # noqa: BLE001
            lines.append(f"  (could not list: {type(e).__name__})")
        lines += ["", f"Instances: {len(found)}"]
        for n, i in enumerate(found, 1):
            mods = len(list((self.game.instances.game_dir(i["id"]) / "mods").glob("*.jar"))) if (self.game.instances.game_dir(i["id"]) / "mods").is_dir() else 0
            lines.append(f"  #{n}: {i.get('type', 'vanilla')} Minecraft {i.get('mc_version')} loader={i.get('loader') or 'none'} {i.get('loader_version', '')} "
                         f"memory={i.get('memory_mb')}MB mods={mods} jvm_args={'custom' if i.get('jvm_args') else 'default'} java={'custom' if i.get('java_path') else 'managed'}")
        lines += ["", "Settings:", json.dumps(c.config.get(), indent=1, sort_keys=True)[:6000]]
        return "\n".join(lines)

    def _tail(self, path: Path, limit: int) -> str:
        try:
            with open(path, "rb") as f:
                f.seek(0, 2)
                size = f.tell()
                f.seek(max(0, size - limit))
                return f.read().decode("utf-8", "replace")
        except OSError:
            return ""

    def preview(self) -> dict:
        names, files, total = self._names(), {}, 0
        raw = {"system.txt": self._system()}
        logs = self.ctx.paths.logs_dir
        for name in ("launcher.log", "launcher.log.1"):
            text = self._tail(logs / name, MAX_LOG)
            if text:
                raw[name] = text
        audit = "\n".join(json.dumps(e) for e in reversed(self.audit.tail(500)))
        if audit:
            raw["audit.log"] = audit
        startup = self._tail(self.ctx.paths.root / "startup.json", 64_000)
        if startup:
            raw["startup.json"] = startup
        listing = []
        for name, text in raw.items():
            clean, n = redact_counted(text, names)
            files[name] = clean.encode("utf-8")
            total += n
            listing.append({"name": name, "size": len(files[name]), "redactions": n})
        handle = uuid.uuid4().hex[:16]
        with self._lock:
            self._held = {h: v for h, v in self._held.items() if time.time() - v["time"] < TTL}
            self._held = {handle: {"files": files, "time": time.time()}}   # one preview at a time
        return {"handle": handle, "files": listing, "redactions": total, "system": files["system.txt"].decode("utf-8")[:12000],
                "notes": ["Player profile names are replaced, and so are tokens, keys, e-mail addresses and your user name inside paths.",
                          "Instance names and mod names are kept, because they help to find a problem. Check the text above before you share the file."]}

    def save(self, handle: object) -> dict:
        if not isinstance(handle, str):
            raise ValidationError("Bad preview handle")
        with self._lock:
            held = self._held.get(handle)
        if held is None:
            raise NotFoundError("That preview has expired. Preview the diagnostics again.")
        out = self.ctx.paths.exports_dir
        name = f"vortexmc-diagnostics-{time.strftime('%Y%m%d-%H%M%S')}.zip"
        buf = BytesIO()
        with zipfile.ZipFile(buf, "w", zipfile.ZIP_DEFLATED) as z:
            for fname, data in held["files"].items():
                z.writestr(fname, data)
        try:
            out.mkdir(parents=True, exist_ok=True)
            (out / name).write_bytes(buf.getvalue())
        except OSError as e:
            raise FileSystemError(f"Could not save the diagnostics: {e}") from e
        self.audit.record("export_diagnostics", name=name, size=buf.tell())
        return {"name": name, "size": buf.tell(), "folder": "exports"}
