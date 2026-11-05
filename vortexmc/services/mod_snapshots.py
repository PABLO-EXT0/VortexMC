"""Undoable changes to an instance's content: `instances/<id>/history/<change>/`.

Before a mod is replaced, updated or deleted, its old file and content.json entry are copied here. Undoing a
change removes what it added and puts the old files back. The newest KEEP changes are kept.
"""
from __future__ import annotations

import logging
import os
import shutil
import time
import uuid
from pathlib import Path

from ..core.errors import NotFoundError, ValidationError
from ..core.fsutil import inside, read_json, write_json
from .content_store import DISABLED, ContentStore
from .instances import Instances

log = logging.getLogger(__name__)
KEEP = 10


class Change:
    """One change being recorded. Call save() before touching a file, commit() when the change is done."""

    def __init__(self, snaps: "Snapshots", instance_id: str, label: str):
        self.snaps, self.instance_id, self.label = snaps, instance_id, label
        self.id = f"{int(time.time() * 1000)}-{uuid.uuid4().hex[:4]}"
        self.dir = snaps.root(instance_id) / self.id
        self.restore: list[dict] = []
        self.added: list[str] = []   # files this change created; `commit` adds them to what it was given
        self.scope = ""              # "packs": listed on the Packs page, not in the mod manager

    def save(self, path: str) -> None:
        """Copy the file at `path` (turned on or off) and its entry, if it exists."""
        game = self.snaps.instances.game_dir(self.instance_id)
        plain = inside(game, path)
        for actual, disabled in ((plain, False), (plain.with_name(plain.name + DISABLED), True)):
            if actual.is_file():
                if any(r["path"] == path for r in self.restore):
                    return
                n = len(self.restore)
                (self.dir / "files").mkdir(parents=True, exist_ok=True)
                shutil.copy2(actual, self.dir / "files" / str(n))
                self.restore.append({"path": path, "n": n, "disabled": disabled,
                                     "entry": self.snaps.store.read(self.instance_id).get(path)})
                return

    def commit(self, added: list[str]) -> None:
        added = list(dict.fromkeys([*self.added, *added]))
        if not self.restore and not added:
            return
        write_json(self.dir / "manifest.json", {"id": self.id, "label": self.label, "time": time.time(),
                                                "restore": self.restore, "added": added, "scope": self.scope})
        self.snaps.prune(self.instance_id)

    def discard(self) -> None:
        shutil.rmtree(self.dir, ignore_errors=True)


class Snapshots:
    def __init__(self, instances: Instances, store: ContentStore):
        self.instances, self.store = instances, store

    def root(self, instance_id: str) -> Path:
        return self.instances.game_dir(instance_id).parent / "history"

    def begin(self, instance_id: str, label: str) -> Change:
        return Change(self, instance_id, label[:120])

    def list(self, instance_id: str) -> list[dict]:
        out = []
        root = self.root(instance_id)
        for d in sorted(root.iterdir(), reverse=True) if root.is_dir() else []:
            m = read_json(d / "manifest.json")
            if isinstance(m, dict) and m.get("id") == d.name:
                out.append({"id": m["id"], "label": str(m.get("label", "")), "time": m.get("time", 0),
                            "files": len(m.get("restore", [])) + len(m.get("added", [])), "scope": str(m.get("scope", ""))})
        return out

    def prune(self, instance_id: str) -> None:
        for old in self.list(instance_id)[KEEP:]:
            shutil.rmtree(self.root(instance_id) / old["id"], ignore_errors=True)

    def purge_old(self, max_age_s: float, instances: Instances) -> int:
        """Delete undo history older than `max_age_s` in every instance (the count cap still applies separately)."""
        gone, now = 0, time.time()
        found, _broken = instances.list()
        for inst in found:
            for change in self.list(inst["id"]):
                if now - float(change["time"] or 0) > max_age_s:
                    shutil.rmtree(self.root(inst["id"]) / change["id"], ignore_errors=True)
                    gone += 1
        return gone

    def undo(self, instance_id: str, change_id: str) -> str:
        """Put everything back as it was before the change. Returns its label."""
        if not change_id.replace("-", "").isalnum():
            raise ValidationError("Bad change id")
        d = self.root(instance_id) / change_id
        m = read_json(d / "manifest.json")
        if not isinstance(m, dict):
            raise NotFoundError("That change can no longer be undone")
        game = self.instances.game_dir(instance_id)
        added = [p for p in m.get("added", []) if isinstance(p, str)]
        restore = [r for r in m.get("restore", []) if isinstance(r, dict) and isinstance(r.get("path"), str)]
        for r in restore:  # check everything first so an undo never half-happens
            plain = inside(game, r["path"])
            if r["path"] not in added and (plain.exists() or plain.with_name(plain.name + DISABLED).exists()):
                raise ValidationError(f"{plain.name} exists again, so this change cannot be undone safely.")
            if not (d / "files" / str(r.get("n"))).is_file():
                raise NotFoundError("The saved files for this change are gone")
        for path in added:
            plain = inside(game, path)
            plain.unlink(missing_ok=True)
            plain.with_name(plain.name + DISABLED).unlink(missing_ok=True)
        entries = {}
        for r in restore:
            plain = inside(game, r["path"])
            target = plain.with_name(plain.name + DISABLED) if r.get("disabled") else plain
            target.parent.mkdir(parents=True, exist_ok=True)
            os.replace(d / "files" / str(r["n"]), target)
            if isinstance(r.get("entry"), dict):
                entries[r["path"]] = r["entry"]
        self.store.put(instance_id, entries, [p for p in added if p not in entries])
        shutil.rmtree(d, ignore_errors=True)
        return str(m.get("label", ""))
