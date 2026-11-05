"""Text config files of Horizon mods: `<game>/config/` (docs/mods.md: "A native mod's config files go in the game's shared config/
folder"). Content mods have none. Only small text files, only with the game stopped; every save keeps a backup that can be put back.
"""
from __future__ import annotations

import hashlib
import os
import re
import time
from pathlib import Path
from typing import Callable

from ..core.errors import NotFoundError, ValidationError
from ..core.fsutil import replace_file
from ..core.security import safe_join
from .instances import Instances

SUFFIXES = (".json", ".json5", ".toml", ".txt", ".properties", ".cfg", ".conf", ".ini", ".yaml", ".yml")
MAX_BYTES = 256 * 1024
MAX_FILES = 300
MAX_DEPTH = 3
BACKUPS = ".vortex/config-backups"
KEEP = 5
NAME = re.compile(r"^[A-Za-z0-9 ._()+-]{1,96}\Z")


def _sha(raw: bytes) -> str:
    return hashlib.sha256(raw).hexdigest()


class HorizonConfig:
    def __init__(self, instances: Instances, is_active: Callable[[str], bool]):
        self.instances, self.is_active = instances, is_active

    def _root(self, instance_id: str) -> Path:
        return self.instances.game_dir(instance_id) / "config"

    def _path(self, instance_id: str, relative: object) -> Path:
        if not isinstance(relative, str) or "\\" in relative:
            raise ValidationError("Pick a config file from the list")
        parts = relative.split("/")
        if len(parts) > MAX_DEPTH or not all(NAME.match(p) and not p.startswith(".") for p in parts) or Path(parts[-1]).suffix.lower() not in SUFFIXES:
            raise ValidationError("Pick a config file from the list")
        path = safe_join(self._root(instance_id), relative)
        if path.is_symlink() or not path.is_file():
            raise NotFoundError("That config file is no longer there")
        return path

    def list(self, instance_id: str) -> list[dict]:
        root, out = self._root(instance_id), []
        for folder, dirs, files in os.walk(root, followlinks=False):
            depth = len(Path(folder).relative_to(root).parts)
            dirs[:] = sorted(d for d in dirs if depth + 1 < MAX_DEPTH and not d.startswith("."))
            for name in sorted(files):
                relative = (Path(folder).relative_to(root) / name).as_posix()
                try:
                    path = self._path(instance_id, relative)
                    size = path.stat().st_size
                except (ValidationError, NotFoundError, OSError):
                    continue
                out.append({"file": relative, "size": size, "editable": size <= MAX_BYTES, "changed": path.stat().st_mtime})
                if len(out) >= MAX_FILES:
                    return out
        return out

    def read(self, instance_id: str, relative: object) -> dict:
        path = self._path(instance_id, relative)
        if path.stat().st_size > MAX_BYTES:
            raise ValidationError("That file is too large to edit here (256 KB at most)")
        raw = path.read_bytes()
        try:
            text = raw.decode("utf-8")
        except UnicodeDecodeError as e:
            raise ValidationError("That file is not plain text") from e
        return {"file": relative, "text": text, "sha": _sha(raw)}

    def _backup_dir(self, instance_id: str, path: Path) -> Path:
        return self.instances.game_dir(instance_id) / BACKUPS / _sha(path.relative_to(self._root(instance_id)).as_posix().encode())[:16]

    def write(self, instance_id: str, relative: object, text: object, sha: object) -> dict:
        """Refuses if the file changed since it was opened. Returns the backup id for Undo."""
        path = self._path(instance_id, relative)
        if self.is_active(instance_id):
            raise ValidationError("Stop the game first: it rewrites its config files as it runs")
        if not isinstance(text, str) or "\x00" in text:
            raise ValidationError("That is not plain text")
        raw = text.encode("utf-8")
        if len(raw) > MAX_BYTES:
            raise ValidationError("That file is too large to edit here (256 KB at most)")
        old = path.read_bytes()
        if _sha(old) != sha:
            raise ValidationError("The file changed since you opened it. Open it again.")
        backup = f"{int(time.time() * 1000)}"
        folder = self._backup_dir(instance_id, path)
        folder.mkdir(parents=True, exist_ok=True)
        (folder / backup).write_bytes(old)
        for stale in sorted(folder.iterdir(), key=lambda p: p.name, reverse=True)[KEEP:]:
            stale.unlink(missing_ok=True)
        self._replace(path, raw)
        return {"backup": backup, "sha": _sha(raw)}

    @staticmethod
    def _replace(path: Path, raw: bytes) -> None:
        part = path.with_name(f".{path.name}.part")
        part.write_bytes(raw)
        replace_file(part, path)

    def undo(self, instance_id: str, relative: object, backup: object) -> bool:
        path = self._path(instance_id, relative)
        if self.is_active(instance_id):
            raise ValidationError("Stop the game first: it rewrites its config files as it runs")
        if not isinstance(backup, str) or not backup.isdigit() or len(backup) > 16:
            raise ValidationError("Bad backup id")
        saved = self._backup_dir(instance_id, path) / backup
        if not saved.is_file():
            raise NotFoundError("That backup is gone")
        self._replace(path, saved.read_bytes())
        return True


__all__ = ["HorizonConfig"]
