"""What VortexMC installed into each instance: `instances/<id>/content.json`, keyed by path inside minecraft/.

M7 (mod manager) and M8 (modpacks) build on this: it records where each file came from so it can be
updated, rolled back and checked for duplicates.
"""
from __future__ import annotations

import threading
import time
from pathlib import Path

from ..core.fsutil import inside, read_json, write_json
from .instances import Instances


class ContentStore:
    def __init__(self, instances: Instances):
        self.instances = instances
        self._lock = threading.RLock()

    def _file(self, instance_id: str) -> Path:
        return self.instances.game_dir(instance_id).parent / "content.json"

    def read(self, instance_id: str) -> dict[str, dict]:
        data = read_json(self._file(instance_id))
        files = data.get("files") if isinstance(data, dict) else None
        return {k: v for k, v in files.items() if isinstance(v, dict)} if isinstance(files, dict) else {}

    def find(self, instance_id: str, source: str, project_id: str) -> tuple[str, dict] | None:
        """The installed file for a project, if its file is still on disk."""
        game = self.instances.game_dir(instance_id)
        for path, entry in self.read(instance_id).items():
            if entry.get("source") == source and entry.get("project_id") == project_id and inside(game, path).is_file():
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
            write_json(self._file(instance_id), {"version": 1, "files": files})

    def listing(self, instance_id: str) -> list[dict]:
        game = self.instances.game_dir(instance_id)
        out = [{"path": p, "present": inside(game, p).is_file(), **e} for p, e in self.read(instance_id).items()]
        return sorted(out, key=lambda e: (e.get("kind", ""), str(e.get("title", "")).lower()))

    def worlds(self, instance_id: str) -> list[str]:
        saves = self.instances.game_dir(instance_id) / "saves"
        if not saves.is_dir():
            return []
        return sorted(d.name for d in saves.iterdir() if d.is_dir() and (d / "level.dat").is_file())
