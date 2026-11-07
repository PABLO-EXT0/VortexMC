"""Bridge methods for the Home hero: custom skin files, stats, the cursor outside the window."""
from __future__ import annotations

from .api_util import bridge, require_str
from .core.errors import ValidationError
from .services import appearance as svc
from .services import home_media as media
from .services.cursor_pos import CursorPosition
from .services.game import GameServices


class HomeMediaApi:
    _ctx = None   # provided by Api
    _game: GameServices = None  # provided by Api
    _cursor = CursorPosition()

    def _tidy(self, config):
        svc.remove_backgrounds(self._ctx.paths.backgrounds_dir, keep=svc.backgrounds_in_use(config["ui"]))
        return config

    # --- custom skin ---
    @bridge
    def set_custom_skin(self, kind, data):
        """kind: skin, cape or flat. data: base64 PNG from the canvas. Stores it and points the matching setting at it."""
        kind = require_str(kind, "kind", max_len=8)
        name = media.save_skin_file(self._ctx.paths.backgrounds_dir, kind, data)
        return self._tidy(self._ctx.config.update({"ui": {media.FILE_KINDS[kind]: name}}))

    @bridge
    def clear_custom_skin(self, kind):
        kind = require_str(kind, "kind", max_len=8)
        if kind not in media.FILE_KINDS:
            raise ValidationError("Unknown skin file kind")
        return self._tidy(self._ctx.config.update({"ui": {media.FILE_KINDS[kind]: ""}}))

    # --- the rest of Home ---
    @bridge
    def get_home_stats(self):
        found, _ = self._game.instances.list()
        store = self._game.content.store
        return media.home_stats(found, lambda i: len(store.read(i["id"])))

    @bridge
    def get_cursor_support(self):
        return self._cursor.support()

    @bridge
    def get_cursor_position(self):
        """Screen pixels, or None. Polled by Home at up to 30 Hz, only while the cursor is outside the window."""
        return self._cursor.read()
