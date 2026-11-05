"""What VortexMC installed into each instance: `instances/<id>/content.json`, keyed by path inside minecraft/.

M7 (mod manager) and M8 (modpacks) build on this: it records where each file came from so it can be
updated, rolled back and checked for duplicates.
"""
from __future__ import annotations

import threading
import time
from pathlib import Path

from ..core.fsutil import inside, read_json_backup, write_json
from .instances import Instances


DISABLED = ".disabled"  # a turned-off mod keeps its name with this added; content.json always uses the plain name


def on_disk(game: Path, path: str) -> str | None:
    """'enabled', 'disabled' or None for a tracked path."""
    plain = inside(game, path)
    if plain.is_file():
        return "enabled"
    return "disabled" if plain.with_name(plain.name + DISABLED).is_file() else None


class ContentStore:
    def __init__(self, instances: Instances):
        self.instances = instances
        self._lock = threading.RLock()

    def _file(self, instance_id: str) -> Path:
        return self.instances.game_dir(instance_id).parent / "content.json"

    def read(self, instance_id: str) -> dict[str, dict]:
        data = read_json_backup(self._file(instance_id))
        files = data.get("files") if isinstance(data, dict) else None
        return {k: v for k, v in files.items() if isinstance(v, dict)} if isinstance(files, dict) else {}

    def find(self, instance_id: str, source: str, project_id: str) -> tuple[str, dict] | None:
        """The installed file for a project, if its file is still on disk."""
        game = self.instances.game_dir(instance_id)
        for path, entry in self.read(instance_id).items():
            if entry.get("source") == source and entry.get("project_id") == project_id and on_disk(game, path):
                return path, entry
        return None

    def record(self, instance_id: str, additions: dict[str, dict], removed: list[str]) -> None:
        with self._lock:
            files = self.read(instance_id)
            for path in removed:
                files.pop(path, None)
            now = time.time()
            for path, entry in additions.items():
                files[path] = {**entry, "installed": now}
            write_json(self._file(instance_id), {"version": 1, "files": files}, backup=True)

    def put(self, instance_id: str, entries: dict[str, dict], remove: list[str]) -> None:
        """Write entries back exactly as they were (rollback); `record` stamps a new install time instead."""
        with self._lock:
            files = self.read(instance_id)
            for path in remove:
                files.pop(path, None)
            files.update(entries)
            write_json(self._file(instance_id), {"version": 1, "files": files}, backup=True)

    def listing(self, instance_id: str) -> list[dict]:
        game = self.instances.game_dir(instance_id)
        out = []
        for p, e in self.read(instance_id).items():
            state = on_disk(game, p)
            out.append({"path": p, "present": state is not None, "disabled": state == "disabled", **e})
        return sorted(out, key=lambda e: (e.get("kind", ""), str(e.get("title", "")).lower()))

    def worlds(self, instance_id: str) -> list[str]:
        saves = self.instances.game_dir(instance_id) / "saves"
        if not saves.is_dir():
            return []
        return sorted(d.name for d in saves.iterdir() if d.is_dir() and (d / "level.dat").is_file())
