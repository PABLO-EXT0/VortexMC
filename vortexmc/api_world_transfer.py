"""Bridge methods for moving worlds between instances and for the world trash. Mixed into Api.

Only ids cross the bridge: instance ids, world folder names the backend listed, world trash ids and undo ids. Every one
is checked again (and the plan rebuilt) on this side before anything touches the disk.
"""
from __future__ import annotations

from .api_util import bridge, require_dict, require_str
from .core.errors import ValidationError
from .services.game import GameServices

ON_CONFLICT = ("ask", "rename", "replace")


def _list(value, name: str, limit: int, max_len: int = 200) -> list[str]:
    if not isinstance(value, list) or not 0 < len(value) <= limit:
        raise ValidationError(f"{name} must be a list of 1 to {limit} items")
    return [require_str(v, name, max_len=max_len) for v in value]


def _options(value) -> dict:
    o = require_dict(value if value is not None else {}, "options")
    conflict = require_str(o.get("conflict", "rename"), "conflict", max_len=16)
    for key in ("backup_first", "accept_risk"):
        if key in o and not isinstance(o[key], bool):
            raise ValidationError(f"{key} must be true or false")
    return {"conflict": conflict, "backup_first": o.get("backup_first") is True, "accept_risk": o.get("accept_risk") is True}


class WorldTransferApi:
    _ctx = None   # provided by Api
    _game: GameServices = None  # provided by Api

    @bridge
    def plan_world_transfer(self, source_id, worlds, target_ids, mode="copy"):
        """What a transfer would do: sizes, version and mod warnings per target, name clashes, free space, blocks."""
        return self._game.world_transfer.plan(require_str(source_id, "source_id", max_len=64), _list(worlds, "worlds", 50),
                                              _list(target_ids, "target_ids", 10, 64), require_str(mode, "mode", max_len=8))

    @bridge
    def start_world_transfer(self, source_id, worlds, target_ids, mode="copy", options=None):
        """Copy or move worlds as a task. options: {conflict: rename|replace|skip, backup_first, accept_risk}.
        The task's result (public) is {mode, done, skipped, failed, undo_id}."""
        sid = require_str(source_id, "source_id", max_len=64)
        names, targets = _list(worlds, "worlds", 50), _list(target_ids, "target_ids", 10, 64)
        mode, opts = require_str(mode, "mode", max_len=8), _options(options)
        transfer = self._game.world_transfer
        transfer.plan(sid, names, targets, mode)          # refuse bad input now, not inside the task
        label = f"{'Copying' if mode == 'copy' else 'Moving'} {len(names)} world{'s' if len(names) != 1 else ''}"

        def run(task):
            result = transfer.run(sid, names, targets, mode, opts, task)
            task.public = result
            return result
        return self._ctx.tasks.start(label, run).to_dict()

    @bridge
    def undo_world_transfer(self, undo_id):
        undo_id = require_str(undo_id, "undo_id", max_len=24)
        transfer = self._game.world_transfer
        return self._ctx.tasks.start("Undoing the world transfer", lambda t: transfer.undo(undo_id, t), cancellable=False).to_dict()

    @bridge
    def list_world_trash(self):
        trash = self._game.world_trash
        return {"items": trash.list(), "stats": trash.stats()}

    @bridge
    def restore_world_trash(self, item_id, instance_id="", on_conflict="ask"):
        """Put a world back: into its own instance, or `instance_id` when that one is gone. A taken name raises
        world_conflict; ask again with rename or replace (the replaced world goes to the world trash)."""
        target = require_str(instance_id, "instance_id", max_len=64, allow_empty=True)
        mode = require_str(on_conflict, "on_conflict", max_len=8)
        if mode not in ON_CONFLICT:
            raise ValidationError("on_conflict must be ask, rename or replace")
        return self._game.world_trash.restore(require_str(item_id, "item_id", max_len=24), target, mode)

    @bridge
    def purge_world_trash(self, item_ids):
        """Delete worlds from the world trash for good (the UI has the person type the name first)."""
        return self._game.world_trash.purge(_list(item_ids, "item_ids", 500, 24))

    @bridge
    def empty_world_trash(self):
        return self._game.world_trash.empty()
