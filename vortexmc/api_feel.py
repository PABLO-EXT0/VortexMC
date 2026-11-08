"""Bridge methods for the feel pass: the download queue, the trash, prefetching and remembering where you were."""
from __future__ import annotations

from .api_util import bridge, require_dict, require_str
from .core.errors import ValidationError
from .services.game import GameServices


class FeelApi:
    _ctx = None   # provided by Api
    _game: GameServices = None  # provided by Api

    # --- downloads ---
    @bridge
    def list_downloads(self):
        """Downloads that stopped (interrupted, paused or failed), grouped, plus how many can resume by themselves."""
        return self._game.downloads.view()

    @bridge
    def resume_downloads(self, group=None):
        """Finish stopped downloads (one group, or every group that can resume). Returns the task, or None."""
        group = None if group is None else require_str(group, "group", max_len=32)
        return self._game.downloads.resume(group)

    @bridge
    def pause_download(self, task_id):
        """Stop a running download but keep its progress (Cancel throws the partial files away)."""
        return self._game.downloads.pause(require_str(task_id, "task_id", max_len=64))

    @bridge
    def dismiss_downloads(self, group):
        self._game.downloads.dismiss(require_str(group, "group", max_len=32))
        return True

    # --- trash ---
    @bridge
    def list_trash(self):
        return {"items": self._game.trash.list(), "stats": self._game.trash.stats()}

    @bridge
    def restore_trash(self, item_id, on_conflict="ask"):
        """Put an item back where it came from. Never overwrites: a taken name raises trash_conflict, and the UI can
        ask again with on_conflict "copy"."""
        return self._game.trash.restore(require_str(item_id, "item_id", max_len=24), require_str(on_conflict, "on_conflict", max_len=8))

    @bridge
    def purge_trash(self, item_id):
        self._game.trash.purge(require_str(item_id, "item_id", max_len=24))
        return True

    @bridge
    def empty_trash(self):
        return self._game.trash.empty()

    # --- disk usage ---
    @bridge
    def get_storage_usage(self):
        """Read-only: where the space goes (folders, each instance, the biggest worlds). Measures the disk, so it can take
        a few seconds on big worlds; the page shows it as it arrives."""
        return self._game.storage_usage.report()

    # --- prefetch and where you were ---
    @bridge
    def prefetch(self, kind, ref):
        """Warm caches for what is about to be opened (metadata only). Returns {state: queued|pending|skipped}."""
        return self._game.prefetch.request(require_str(kind, "kind", max_len=16), require_dict(ref, "ref"))

    @bridge
    def cancel_prefetch(self, kind, ref):
        return self._game.prefetch.cancel(require_str(kind, "kind", max_len=16), ref)

    @bridge
    def save_session(self, session):
        """Remember the page, scroll position, chosen instance/tab, search text and filters (small, nothing secret)."""
        if not isinstance(session, dict):
            raise ValidationError("session must be an object")
        self._ctx.config.update({"session": session})
        return True
