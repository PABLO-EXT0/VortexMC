"""Safe mode: start an instance with every mod turned off and the launcher's own JVM defaults, then put it back.

Nothing about the instance is changed for good. Mods are turned off the way the mod manager does it (`x.jar` becomes
`x.jar.disabled`; if that name is taken, `x.jar.safemode`) and a record of exactly which files were renamed is written
to `instances/<id>/safe_mode.json` first, so the next start of the launcher can put them back even after a crash. The
instance's own JVM arguments and Java path are not used for this run, and its memory is capped.
"""
from __future__ import annotations

import logging
import os
import threading
import time
from pathlib import Path

from ..core.audit import AuditLog
from ..core.errors import ValidationError
from ..core.fsutil import read_json, write_json
from .content_store import DISABLED
from .instances import Instances

log = logging.getLogger(__name__)

FALLBACK = ".safemode"
SAFE_MEMORY_MB = 4096        # enough for a clean game, small enough for any machine that can run it at all
MAX_FILES = 5000


class SafeMode:
    def __init__(self, instances: Instances, audit: AuditLog | None = None):
        self.instances, self.audit = instances, audit
        self._lock = threading.RLock()

    def _record(self, instance_id: str) -> Path:
        return self.instances.game_dir(instance_id).parent / "safe_mode.json"

    def active(self, instance_id: str) -> bool:
        return self._record(instance_id).is_file()

    def settings(self, instance: dict) -> dict:
        """What the launch uses instead of the instance's own values."""
        return {"jvm_args": "", "java_path": "", "memory_mb": min(int(instance.get("memory_mb") or SAFE_MEMORY_MB), SAFE_MEMORY_MB)}

    def begin(self, instance_id: str) -> dict:
        """Turn every mod off. Returns {disabled: n}. Safe to call twice: the second call finds nothing left to turn off."""
        instance = self.instances.get(instance_id)
        if instance.get("type") == "horizon":
            raise ValidationError("Safe mode is for Java Edition instances. Horizon does not load Java mods.")
        folder = self.instances.game_dir(instance_id) / "mods"
        with self._lock:
            moved: list[list[str]] = list((read_json(self._record(instance_id)) or {}).get("renamed", []))
            try:
                names = sorted(f.name for f in folder.iterdir() if f.is_file() and f.name.lower().endswith(".jar")) if folder.is_dir() else []
            except OSError as e:
                raise ValidationError(f"Could not read the mods folder: {e}") from e
            plan = []
            for name in names[:MAX_FILES]:
                target = name + DISABLED
                if (folder / target).exists():
                    target = name + FALLBACK
                if (folder / target).exists():
                    continue
                plan.append([name, target])
            # The record goes first: a crash between two renames must still leave a way back.
            write_json(self._record(instance_id), {"version": 1, "started": time.time(), "renamed": moved + plan})
            done = 0
            for name, target in plan:
                try:
                    os.replace(folder / name, folder / target)
                    done += 1
                except OSError as e:
                    log.warning("Safe mode could not turn off %s: %s", name, e)
        if self.audit:
            self.audit.record("safe_mode_start", instance=instance_id, mods_off=done)
        return {"disabled": done}

    def restore(self, instance_id: str) -> int:
        """Put every renamed mod back. A mod whose original name is taken again (the person added it) stays as it is."""
        record = read_json(self._record(instance_id))
        if not isinstance(record, dict):
            return 0
        folder = self.instances.game_dir(instance_id) / "mods"
        back, stuck = 0, False
        with self._lock:
            for pair in record.get("renamed", []):
                if not (isinstance(pair, list) and len(pair) == 2 and all(isinstance(x, str) for x in pair)):
                    continue
                name, target = pair
                if "/" in name or "\\" in name or "/" in target or "\\" in target or ".." in name:
                    continue   # the record is on disk, so it is not trusted either
                src, dst = folder / target, folder / name
                try:
                    if src.is_file() and not dst.exists():
                        os.replace(src, dst)
                        back += 1
                except OSError as e:     # a file still locked by a running game: keep the record, try again next time
                    stuck = True
                    log.warning("Safe mode could not turn %s back on: %s", name, e)
            if not stuck:
                try:
                    self._record(instance_id).unlink(missing_ok=True)
                except OSError:
                    pass
        if self.audit:
            self.audit.record("safe_mode_end", instance=instance_id, mods_back=back)
        return back

    def recover_all(self) -> None:
        """After a crash of the launcher itself: restore anything a previous run left switched off."""
        found, _ = self.instances.list()
        for instance in found:
            if self.active(instance["id"]):
                self.restore(instance["id"])
