"""World trash crash recovery: finish purges and moves a crash interrupted, describe items whose note was lost.

Only folders named like our own items are touched, links are skipped, and a half-deleted original is finished only
when what is left of it is part of the verified copy in the trash.
"""
from __future__ import annotations

import logging
import shutil
import time
from pathlib import Path

from ..core.errors import ValidationError, VortexError
from ..core.fsutil import read_json, write_json
from ..core.security import safe_join
from . import world_copy
from .instances import ID as INSTANCE_ID
from .trash import remove_tree
from .world_facts import level_facts
from .world_trash import ITEM_ID, PURGING, _size, clean_meta

log = logging.getLogger(__name__)


def recover(trash) -> None:
    """Finish what a crash interrupted: half-done purges, half-done moves in, orphaned item folders."""
    try:
        children = list(trash.root.iterdir())
    except OSError:
        return
    for p in children:
        if p.is_symlink():
            continue
        if p.name.startswith(PURGING) and ITEM_ID.match(p.name[len(PURGING):]) and p.is_dir():
            remove_tree(p)
            continue
        if not (ITEM_ID.match(p.name) and p.is_dir()):
            continue
        try:
            _recover_one(trash, p)
        except (OSError, VortexError):
            log.exception("Could not tidy a world trash item")

def _recover_one(trash, home: Path) -> None:
    raw = read_json(home / "meta.json")
    shutil.rmtree(home / "world.part", ignore_errors=True)       # a copy in that never finished: the source is intact
    if not (home / "world").is_dir():
        if not isinstance(raw, dict) or time.time() - home.stat().st_mtime > 600:
            shutil.rmtree(home, ignore_errors=True)
        return
    if not isinstance(raw, dict) or raw.get("id") != home.name:  # damaged or missing note: describe it again from the world
        facts = level_facts(home / "world")
        size, _ = _size(home / "world")
        when = home.stat().st_mtime
        write_json(home / "meta.json", {"id": home.name, "world_name": facts["name"] or "World", "folder": "World",
                                        "size": size, "data_version": facts["data_version"], "version": facts["version"],
                                        "deleted_at": when, "purge_at": when + trash.retention, "reason": "adopted",
                                        "state": "ready"})
        return
    meta = clean_meta(raw, home.name)
    pending = meta["source_pending"]
    if pending:
        _finish_source(trash, pending, home / "world")
        raw.pop("source_pending", None)
    if raw.get("state") != "ready" or pending:
        raw["state"] = "ready"
        write_json(home / "meta.json", raw)

def _finish_source(trash, pending: dict, copy: Path) -> None:
    """The world was copied here and its original was being deleted. Finish only if what is left is part of the copy."""
    iid, name = pending.get("instance_id"), pending.get("folder")
    if not (isinstance(iid, str) and INSTANCE_ID.match(iid) and isinstance(name, str)):
        return
    try:
        src = safe_join(trash.instances.game_dir(iid) / "saves", name)
    except ValidationError:
        return
    if not src.is_dir() or src.is_symlink():
        return
    left, kept = world_copy.scan(src), world_copy.scan(copy)
    if all(kept.files.get(k) == v for k, v in left.files.items()):
        remove_tree(src)
