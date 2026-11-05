"""Undo for Horizon mod updates: `instances/<id>/horizon-history/<change>/`.

Before files are replaced, the old copies, their source notes and whether each was on are kept here, so a whole update-all
goes back in one step. The record is on disk, so nothing in it is trusted: paths are re-checked against the mod folders.
"""
from __future__ import annotations

import logging
import shutil
import time
import uuid
from pathlib import Path

from ..core.errors import NotFoundError, ValidationError
from ..core.fsutil import read_json, replace_file, write_json
from ..core.security import safe_join
from .horizon_store import FOLDERS, ModStore, set_enabled
from .instances import Instances

log = logging.getLogger(__name__)
KEEP = 10


def _mod_path(game_dir: Path, relative: object) -> Path:
    if isinstance(relative, str) and relative.count("/") == 1:
        for folder, suffix in FOLDERS.values():
            if relative.startswith(f"{folder}/") and relative.endswith(suffix):
                return safe_join(game_dir, relative)
    raise ValidationError("That change names a file outside the mod folders")


class Change:
    def __init__(self, history: "History", instance_id: str, label: str):
        self.history, self.instance_id, self.label = history, instance_id, label[:120]
        self.id = f"{int(time.time() * 1000)}-{uuid.uuid4().hex[:4]}"
        self.dir = history.root(instance_id) / self.id
        self.saved: list[dict] = []
        self.added: list[str] = []

    def save(self, row: dict, note: dict | None) -> None:
        store = self.history.store(self.instance_id)
        source = _mod_path(store.game_dir, row["file"])
        (self.dir / "files").mkdir(parents=True, exist_ok=True)
        n = len(self.saved)
        shutil.copy2(source, self.dir / "files" / str(n))
        self.saved.append({"file": row["file"], "n": n, "id": row["id"], "on": bool(row.get("enabled")), "note": note, "version": row.get("version", "")})

    def commit(self) -> str:
        write_json(self.dir / "manifest.json", {"id": self.id, "label": self.label, "time": time.time(), "saved": self.saved, "added": self.added})
        self.history.prune(self.instance_id)
        return self.id

    def roll_back(self) -> None:
        """A change that failed part-way: put back what it already touched, then forget it."""
        self.history.put_back(self.instance_id, self.dir, self.saved, self.added)
        shutil.rmtree(self.dir, ignore_errors=True)


class History:
    def __init__(self, instances: Instances):
        self.instances = instances

    def root(self, instance_id: str) -> Path:
        return self.instances.game_dir(instance_id).parent / "horizon-history"

    def store(self, instance_id: str) -> ModStore:
        return ModStore(self.instances.game_dir(instance_id))

    def begin(self, instance_id: str, label: str) -> Change:
        return Change(self, instance_id, label)

    def list(self, instance_id: str) -> list[dict]:
        out, root = [], self.root(instance_id)
        for d in sorted(root.iterdir(), reverse=True) if root.is_dir() else []:
            m = read_json(d / "manifest.json")
            if isinstance(m, dict) and m.get("id") == d.name:
                out.append({"id": m["id"], "label": str(m.get("label", ""))[:120], "time": m.get("time", 0), "files": len(m.get("saved", []))})
        return out

    def prune(self, instance_id: str) -> None:
        for old in self.list(instance_id)[KEEP:]:
            shutil.rmtree(self.root(instance_id) / old["id"], ignore_errors=True)

    def put_back(self, instance_id: str, folder: Path, saved: list, added: list) -> None:
        store = self.store(instance_id)
        for relative in added:
            _mod_path(store.game_dir, relative).unlink(missing_ok=True)
        for item in saved:
            source = folder / "files" / str(item.get("n"))
            if not source.is_file():
                raise NotFoundError("The saved files for this change are gone")
            target = _mod_path(store.game_dir, item.get("file"))
            part = target.with_name(f".{target.name}.part")
            target.parent.mkdir(parents=True, exist_ok=True)
            shutil.copyfile(source, part)
            replace_file(part, target)
            if isinstance(item.get("note"), dict):
                store._note_source(item["file"], item["note"])
            if isinstance(item.get("id"), str) and item["id"]:
                set_enabled(store.game_dir, item["id"], item.get("on") is True)

    def undo(self, instance_id: str, change_id: object) -> str:
        if not isinstance(change_id, str) or not change_id.replace("-", "").isalnum() or len(change_id) > 40:
            raise ValidationError("Bad change id")
        folder = self.root(instance_id) / change_id
        m = read_json(folder / "manifest.json")
        if not isinstance(m, dict) or m.get("id") != change_id:
            raise NotFoundError("That update can no longer be undone")
        self.put_back(instance_id, folder, [i for i in m.get("saved", []) if isinstance(i, dict)], [a for a in m.get("added", []) if isinstance(a, str)])
        shutil.rmtree(folder, ignore_errors=True)
        return str(m.get("label", ""))
