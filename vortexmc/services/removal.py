"""Removing worlds and whole instances.

Small things (a mod, a screenshot, a pack) go to the trash at once and show an Undo toast. Worlds and instances are
big and cannot be brought back once the trash purges them, so the person decides first: the dialog gets `*_info`
(size, whether it fits in the trash, whether a backup exists) and then calls `remove_*` with a mode.
A recent-enough backup is the one case that skips the question: the data is safe, so it goes to the trash with Undo.
"""
from __future__ import annotations

from pathlib import Path
from typing import Callable

from ..core.audit import AuditLog
from ..core.errors import FileSystemError, ValidationError
from .backups import Backups
from .instances import Instances
from .trash import Trash, remove_tree, tree_size
from .worlds import Worlds

MODES = ("trash", "permanent")


class Removal:
    def __init__(self, instances: Instances, worlds: Worlds, backups: Backups, trash: Trash, audit: AuditLog,
                 is_active: Callable[[str], bool]):
        self.instances, self.worlds, self.backups, self.trash, self.audit, self.is_active = \
            instances, worlds, backups, trash, audit, is_active

    def _backed_up(self, instance_id: str, kind: str, world: str = "") -> int:
        try:
            return sum(1 for b in self.backups.list(instance_id)
                       if b["kind"] == kind and (kind == "instance" or b["world"] == world))
        except Exception:   # a damaged backup folder just means "no known backup"
            return 0

    def _info(self, path: Path, name: str, backups: int) -> dict:
        size = tree_size(path)
        return {"name": name, "size": size, "fits": self.trash.fits(size), "backups": backups,
                "needs_confirm": backups == 0, "keep_days": int(self.trash.keep_seconds // 86400)}

    # --- instances ---
    def instance_info(self, instance_id: str) -> dict:
        inst = self.instances.get(instance_id)
        return self._info(self.instances._dir(instance_id), inst["name"], self._backed_up(instance_id, "instance"))

    def remove_instance(self, instance_id: str, mode: str) -> dict:
        if mode not in MODES:
            raise ValidationError("mode must be trash or permanent")
        inst = self.instances.get(instance_id)
        if self.is_active(instance_id):
            raise ValidationError("Stop the game first")
        folder = self.instances._dir(instance_id)
        if mode == "permanent":
            size = tree_size(folder)
            self.instances.delete(instance_id)
            self.audit.record("delete", kind="instance", label=inst["name"], size=size, instance=instance_id)
            return {"mode": mode, "trash_id": ""}
        item = self.trash.put(kind="instance", source=folder, label=inst["name"], instance_id=instance_id)
        return {"mode": mode, "trash_id": item["id"]}

    # --- worlds ---
    def world_info(self, instance_id: str, world: str) -> dict:
        folder = self.worlds.path(instance_id, world)
        return self._info(folder, folder.name, self._backed_up(instance_id, "world", folder.name))

    def remove_world(self, instance_id: str, world: str, mode: str) -> dict:
        if mode not in MODES:
            raise ValidationError("mode must be trash or permanent")
        if self.is_active(instance_id):
            raise ValidationError("Stop the game first")
        folder = self.worlds.path(instance_id, world)
        if mode == "permanent":
            size = tree_size(folder)
            try:
                remove_tree(folder)
            except FileSystemError:
                raise
            self.audit.record("delete", kind="world", label=folder.name, size=size, instance=instance_id)
            return {"mode": mode, "trash_id": ""}
        item = self.trash.put(kind="world", source=folder, label=folder.name, instance_id=instance_id)
        return {"mode": mode, "trash_id": item["id"]}


__all__ = ["Removal", "MODES"]
