"""Launcher self-update: check, verify, download, apply. See update_manifest.py for what is trusted and why.

Nothing is installed unless: the manifest's Ed25519 signature verifies against the key built into the launcher, the
version is newer than the running one (downgrades are refused), and the downloaded file matches the signed size and
sha256. The check is the only network call made on its own (at most every 6 hours, and only if the player kept
"check for updates" on; the Home changelog card's read of the release notes, release_notes.py, is gated by the same
switch); installing always waits for a click.
"""
from __future__ import annotations

import json
import logging
import os
import re
import shutil
import time
from pathlib import Path
from typing import Callable

from .. import __version__, release_info
from ..core.errors import FileSystemError, ValidationError
from ..core.events import EventBus
from ..core.paths import is_frozen
from ..core.security import hash_file
from ..core.tasks import Task
from . import update_apply
from .update_fetch import Fetcher
from .update_manifest import MAX_ASSET_BYTES, MAX_MANIFEST, UpdateError, is_newer, parse_manifest, platform_key

log = logging.getLogger(__name__)

AUTO_INTERVAL = 6 * 3600
_REPO = re.compile(r"^[A-Za-z0-9_.-]{1,39}/[A-Za-z0-9_.-]{1,100}\Z")


def release_identity(environ=None) -> tuple[str, str]:
    """(repo, public key). A development checkout may override both from the environment; a shipped build never does."""
    env = os.environ if environ is None else environ
    repo, key = release_info.UPDATE_REPO, release_info.UPDATE_PUBLIC_KEY
    if not is_frozen():
        repo, key = env.get("VORTEX_UPDATE_REPO", repo).strip(), env.get("VORTEX_UPDATE_KEY", key).strip()
    return repo, key


class Updater:
    def __init__(self, updates_dir: Path, bus: EventBus, *, identity: Callable[[], tuple[str, str]] = release_identity,
                 fetcher: Fetcher | None = None, platform: str | None = None, busy: Callable[[], bool] = lambda: False,
                 now: Callable[[], float] = time.time, version: str = __version__):
        self.dir, self.bus, self._identity = Path(updates_dir), bus, identity
        self._fetch, self._platform, self._busy, self._now, self.version = fetcher or Fetcher(), platform, busy, now, version
        self._state_file = self.dir / "state.json"
        self._last: dict | None = None

    # --- identity --------------------------------------------------------
    def _ident(self) -> tuple[str, str] | None:
        repo, key = self._identity()
        return (repo, key) if _REPO.match(repo or "") and key else None

    def _plat(self) -> str | None:
        return self._platform or platform_key()

    # --- status ----------------------------------------------------------
    def _status(self, state: str, **extra) -> dict:
        return {"state": state, "current": self.version, "latest": None, "released": "", "notes": "", "asset": None,
                "can_install": False, "checked_at": None, "message": "", **extra}

    def status(self) -> dict:
        """The last result, without touching the network. Re-judged against the running version every time."""
        if self._ident() is None:
            return self._status("unconfigured", message="Updates are not set up in this copy of VortexMC.")
        if self._last is None:
            try:
                self._last = json.loads(self._state_file.read_text(encoding="utf-8"))
            except (OSError, ValueError):   # a damaged state file only means the next check runs sooner
                self._last = None
        last = self._last if isinstance(self._last, dict) else None
        if last and last.get("state") == "available" and not is_newer(str(last.get("latest")), self.version):
            return self._status("current", checked_at=last.get("checked_at"))
        return {**self._status("unknown"), **last, "current": self.version} if last else self._status("unknown")

    def _remember(self, status: dict) -> dict:
        self._last = status
        try:
            self.dir.mkdir(parents=True, exist_ok=True)
            tmp = self._state_file.with_suffix(".tmp")
            tmp.write_text(json.dumps(status), encoding="utf-8")
            os.replace(tmp, self._state_file)
        except OSError:
            log.warning("Could not save the update state")
        return status

    # --- check -----------------------------------------------------------
    def _manifest(self) -> dict:
        repo, key = self._ident() or ("", "")
        base = f"https://github.com/{repo}/releases/latest/download"
        data = self._fetch.get(f"{base}/update.json", MAX_MANIFEST)
        signature = self._fetch.get(f"{base}/update.json.sig", 1024)
        return parse_manifest(data, key, signature)

    def check(self, force: bool = False) -> dict:
        if self._ident() is None:
            return self.status()
        if not force:
            last = self.status()
            when = last.get("checked_at")
            if isinstance(when, (int, float)) and 0 <= self._now() - when < AUTO_INTERVAL:   # the file is not trusted to be sane
                return last
        checked = self._now()
        try:
            m = self._manifest()
        except UpdateError as e:
            return self._remember(self._status("error", message=e.message, checked_at=checked))
        asset = m["assets"].get(self._plat() or "")
        if not is_newer(m["version"], self.version):
            return self._remember(self._status("current", latest=m["version"], checked_at=checked))
        status = self._status("available", latest=m["version"], released=m["released"], notes=m["notes"],
                              checked_at=checked, can_install=asset is not None,
                              asset=asset and {k: asset[k] for k in ("name", "size", "kind")},
                              message="" if asset else "This version has no download for your system yet.")
        self._remember(status)
        self.bus.emit("update", status)
        return status

    # --- install ---------------------------------------------------------
    def install(self, task: Task) -> dict:
        """Download, verify, apply. Re-fetches and re-verifies the manifest instead of trusting the last check."""
        if self._busy():
            raise ValidationError("Close the game first. Updating restarts VortexMC.")
        repo, _ = self._ident() or ("", "")
        task.update(0.02, "Checking the update signature")
        m = self._manifest()
        if not is_newer(m["version"], self.version):
            raise UpdateError("Already up to date (VortexMC never installs an older version)")
        asset = m["assets"].get(self._plat() or "")
        if asset is None:
            raise UpdateError("This version has no download for your system yet")
        self.cleanup()
        stage = self.dir / f"stage-{os.urandom(6).hex()}"
        staged = stage / asset["name"]
        try:
            stage.mkdir(parents=True)

            def progress(done: int, total: int) -> None:
                task.check_cancelled()
                task.update(0.05 + 0.85 * min(1.0, done / max(1, total)), "Downloading the update")
            url = f"https://github.com/{repo}/releases/download/v{m['version']}/{asset['name']}"
            self._fetch.get(url, min(asset["size"], MAX_ASSET_BYTES), dest=staged, progress=progress)
            task.update(0.92, "Verifying the download")
            if staged.stat().st_size != asset["size"] or hash_file(staged, "sha256") != asset["sha256"]:
                raise UpdateError("The download does not match the signed update, so it was deleted")
            task.update(0.97, "Applying the update")
            result = update_apply.apply(asset["kind"], staged)
        except (OSError, UpdateError) as e:
            shutil.rmtree(stage, ignore_errors=True)
            if isinstance(e, OSError):
                raise FileSystemError(f"Could not stage the update: {e}") from e
            raise
        except BaseException:
            shutil.rmtree(stage, ignore_errors=True)
            raise
        if result["result"] == "replaced":
            shutil.rmtree(stage, ignore_errors=True)
        task.update(1.0, "Done")
        return {**result, "version": m["version"]}

    def cleanup(self, max_age: float = 86400) -> None:
        """Remove staging folders left behind by earlier attempts."""
        try:
            for d in self.dir.glob("stage-*"):
                if d.is_dir() and self._now() - d.stat().st_mtime > max_age:
                    shutil.rmtree(d, ignore_errors=True)
        except OSError:
            pass

