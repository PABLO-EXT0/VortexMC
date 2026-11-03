"""Bridge methods for themes and background images. Mixed into Api."""
from __future__ import annotations

from .api_util import bridge, require_str
from .core.config import DEFAULTS
from .core.errors import ValidationError
from .services import appearance as svc


class AppearanceApi:
    _ctx = None  # provided by Api

    @bridge
    def export_theme(self, name):
        name = require_str(name, "name", max_len=60).strip()
        if not name:
            raise ValidationError("Give the theme a name first")
        path = svc.export_theme(self._ctx.paths.themes_dir, name, self._ctx.config.get()["ui"])
        return {"path": str(path), "name": path.name}

    @bridge
    def import_theme(self, text):
        if not isinstance(text, str):
            raise ValidationError("Theme file must be text")
        return self._ctx.config.update({"ui": svc.parse_theme(text)})

    @bridge
    def set_background(self, data):
        """data is the image as base64 text (the UI reads the picked file)."""
        ctx = self._ctx
        name = svc.save_background(ctx.paths.backgrounds_dir, data)
        try:
            config = ctx.config.update({"ui": {"bg_image": name}})
        except Exception:
            svc.remove_backgrounds(ctx.paths.backgrounds_dir, keep=ctx.config.get()["ui"]["bg_image"])
            raise
        svc.remove_backgrounds(ctx.paths.backgrounds_dir, keep=name)
        return config

    @bridge
    def clear_background(self):
        config = self._ctx.config.update({"ui": {"bg_image": ""}})
        svc.remove_backgrounds(self._ctx.paths.backgrounds_dir)
        return config

    @bridge
    def reset_appearance(self):
        """Back to defaults. Language is not an appearance setting, so it stays."""
        defaults = {k: v for k, v in DEFAULTS["ui"].items() if k != "language"}
        config = self._ctx.config.update({"ui": defaults})
        svc.remove_backgrounds(self._ctx.paths.backgrounds_dir)
        return config
