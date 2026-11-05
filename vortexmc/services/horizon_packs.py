""".hpack: reviewing before anything happens, and exporting what an instance plays.

The format is docs/api/mod-index.md. A pack holds a mod list and a few settings files, no mods: each mod comes from the index and
is checked like any registry file. Install goes review > confirm > install on a held handle; the review is what the M17 screen
shows, including how many mods bring code that will compile on this machine.
"""
from __future__ import annotations

import json
import re
import secrets
import shutil
import threading
import time
import zipfile
from pathlib import Path

from ..core.audit import AuditLog
from ..core.errors import NotFoundError, ValidationError, VortexError
from ..core.paths import Paths
from ..core.security import clean_file_name, is_executable_name
from ..core.tasks import SubTask, Task
from .horizon_browser import clean
from .horizon_bundle import Info, PACK, read_file
from .horizon_mods import HorizonMods
from .horizon_store import ModStore, PACK_DIR, read_enabled

TTL = 1800.0
MAX_OPEN = 8
SETTINGS = ("options.txt", "horizon-graphics.txt", "horizon-extras.txt")
VERSION_TEXT = re.compile(r"^[A-Za-z0-9._+-]{1,32}\Z")


class HorizonPacks:
    def __init__(self, paths: Paths, mods: HorizonMods, audit: AuditLog):
        self.mods, self.audit, self.paths = mods, audit, paths
        self.registry = mods.registry
        self.work = paths.tmp_dir / "horizon-packs"
        self._held: dict[str, dict] = {}
        self._lock = threading.Lock()

    def _hold(self, instance_id: str, path: Path, info: Info, origin: str) -> str:
        handle = secrets.token_urlsafe(18)
        with self._lock:
            now = time.monotonic()
            for key in [k for k, v in self._held.items() if v["at"] + TTL < now or len(self._held) >= MAX_OPEN]:
                del self._held[key]
                shutil.rmtree(self.work / key, ignore_errors=True)
            folder = self.work / handle
            folder.mkdir(parents=True, exist_ok=True)
            held = folder / "pack.hpack"
            shutil.copyfile(path, held)
            self._held[handle] = {"at": now, "instance": instance_id, "path": held, "origin": origin}
        return handle

    def _entry(self, handle: object, instance_id: str) -> dict:
        entry = self._held.get(handle) if isinstance(handle, str) else None
        if entry is None or entry["instance"] != instance_id:
            raise NotFoundError("Review the pack again")
        return entry

    def discard(self, handle: object) -> None:
        with self._lock:
            if isinstance(handle, str) and self._held.pop(handle, None):
                shutil.rmtree(self.work / handle, ignore_errors=True)

    # --- review ---
    def review_file(self, instance_id: str, path: Path) -> dict:
        self.mods.native.mod_store(instance_id)
        info = read_file(path)
        if info.kind != "pack":
            raise ValidationError("That is not a modpack")
        return self._review(instance_id, path, info, "file")

    def review_registry(self, instance_id: str, project_id: str, task: Task) -> dict:
        self.mods.native.mod_store(instance_id)
        project = self.registry.project(project_id)
        if project.get("kind") != "modpack":
            raise ValidationError("That is not a modpack")
        version = self.registry._newest(project, str(self.mods.instances.get(instance_id).get("mc_version") or ""))
        if version is None:
            raise VortexError("This pack has no version for this game")
        path = self.registry._fetch(project, version, task, (0.0, 1.0))
        return self._review(instance_id, path, self.registry.verify(path, project, version), "registry")

    def _review(self, instance_id: str, path: Path, info: Info, origin: str) -> dict:
        """In the shape of the M17 review screen. `skipped` are mods the index cannot supply: those stop the install."""
        data = info.manifest
        skipped, listed, natives, total = [], 0, 0, 0
        for m in data.get("mods", []):
            try:
                project = self.registry.project(m["id"])
            except NotFoundError:
                skipped.append({"title": clean(m["id"], 64), "reason": "Not in Horizon's registry", "page": ""})
                continue
            version = next((v for v in self.registry._versions(project) if v.get("version") == m["version"] and v["file"].get("sha256") == m["sha256"]), None)
            reason = self.registry.revoked(m["id"], m["sha256"])
            if version is None or reason:
                skipped.append({"title": clean(m["id"], 64), "reason": clean(reason, 200) or "This exact version is not listed", "page": ""})
                continue
            listed += 1
            natives += project.get("kind") == "native-mod"
            total += version["file"].get("size") if isinstance(version["file"].get("size"), int) else 0
        with zipfile.ZipFile(path) as zf:
            members = [i for i in zf.infolist() if not i.is_dir() and i.filename != PACK]
        programs = [i.filename[:120] for i in members if is_executable_name(i.filename)]
        problems = [{"code": "note", "level": "warning", "message": f"{natives} of these mods {'are' if natives != 1 else 'is'} native code. Nothing compiles now: you review them again before the game is prepared."}] if natives else []
        return {"kind": "modpack", "handle": self._hold(instance_id, path, info, origin), "name": clean(info.name, 80), "version": clean(info.version, 32), "author": ", ".join(clean(a, 40) for a in (data.get("authors") or [])[:4] if isinstance(a, str)),
                "source": "horizon" if origin == "registry" else "file", "source_name": "", "mc_version": clean(data.get("game"), 16), "loader": "", "loader_label": "", "loader_version": "", "files": listed, "download_bytes": total,
                "overrides": {"files": len(members), "bytes": sum(i.file_size for i in members), "jars": 0}, "total_files": listed + len(members), "total_bytes": total + sum(i.file_size for i in members),
                "hosts": ["github.com"] if listed else [], "summary": clean(data.get("description"), 300), "problems": problems, "server_only": 0, "skipped": skipped, "programs": programs[:8], "program_count": len(programs),
                "jvm_args": "", "args": [], "launch_commands": [], "optional": [], "needs_version": False, "fixed_name": True}

    def install(self, instance_id: str, handle: str, task: Task) -> dict:
        store = self.mods.native.mod_store(instance_id)
        entry = self._entry(handle, instance_id)
        info = read_file(entry["path"])
        self.registry._install_pack(store, entry["path"], info, SubTask(task, 0.0, 0.95))
        store.add(entry["path"], {"source": "registry" if entry["origin"] == "registry" else "local", "project": info.id, "version": info.version})
        self.mods.native.adopt_build(instance_id)
        self.audit.record("horizon_pack_installed", instance=instance_id, pack=info.id, version=info.version, sha256=info.sha256[:16])
        self.discard(handle)
        return {"id": info.id, "mods": len(info.manifest.get("mods", [])), "ready": self.mods._ready(instance_id, store)}

    def requires(self, store: ModStore) -> list[dict]:
        """What each installed pack lists. The only dependency Horizon's formats declare between mods."""
        out = []
        folder = store.game_dir / PACK_DIR
        for path in sorted(folder.glob("*.hpack")) if folder.is_dir() else ():
            try:
                info = read_file(path)
            except ValidationError:
                continue
            out.extend({"pack": info.name, "id": m["id"], "version": m["version"], "on": m.get("on", True) is not False} for m in info.manifest.get("mods", []))
        return out

    # --- export ---
    def export_plan(self, instance_id: str) -> dict:
        """Only mods the index holds at exactly these bytes can go in a pack: the rest have no download to point at."""
        instance, store = self.mods.native._instance(instance_id)
        on = read_enabled(store.game_dir)
        take, left = [], []
        for row in store.rows():
            if row["kind"] not in ("native", "content") or row["error"]:
                continue
            found = self.registry.find_file(row["id"], row["sha256"]) if row["sha256"] else None
            (take if found else left).append({"id": row["id"], "name": row["name"], "version": row["version"], "sha256": row["sha256"], "on": row["id"] in on})
        return {"mods": take, "left_out": left, "game": str(instance.get("mc_version") or ""), "name": clean(instance.get("name"), 64)}

    def export(self, instance_id: str, version: str, with_settings: bool) -> dict:
        plan = self.export_plan(instance_id)
        if not plan["mods"]:
            raise ValidationError("None of these mods are in Horizon's registry, so a pack could not list them")
        if not VERSION_TEXT.match(version):
            raise ValidationError("Use letters, digits, dots and dashes for the version")
        pack_id = re.sub(r"[^a-z0-9_]", "_", plan["name"].lower()).strip("_")[:64] or "pack"
        lines = ["format = 1", f"id = {json.dumps(pack_id)}", f"name = {json.dumps(plan['name'] or pack_id)}", f"version = {json.dumps(version)}", 'description = ""', "authors = []", f"game = {json.dumps(plan['game'])}", ""]
        for m in plan["mods"]:
            lines += ["[[mods]]", f"id = {json.dumps(m['id'])}", f"version = {json.dumps(m['version'])}", f"sha256 = {json.dumps(m['sha256'])}", f"on = {'true' if m['on'] else 'false'}", ""]
        target = self.paths.exports_dir / clean_file_name(f"{pack_id}-{version}.hpack", "pack.hpack")
        game = self.mods.instances.game_dir(instance_id)
        part = target.with_name(f".{target.name}.part")
        with zipfile.ZipFile(part, "w", zipfile.ZIP_DEFLATED) as zf:
            zf.writestr(PACK, "\n".join(lines))
            for name in SETTINGS if with_settings else ():
                source = game / name
                if source.is_file() and not source.is_symlink():
                    zf.write(source, f"overrides/{name}")
        read_file(part.rename(target))    # what was written must read back as a valid pack
        self.audit.record("horizon_pack_exported", instance=instance_id, pack=pack_id, mods=len(plan["mods"]))
        return {"file": target.name, "mods": len(plan["mods"]), "left_out": [m["name"] for m in plan["left_out"]]}
