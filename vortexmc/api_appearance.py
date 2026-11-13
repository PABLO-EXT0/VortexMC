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
        patch = svc.parse_theme(text)
        ui = self._ctx.config.get()["ui"]
        themes, theme_id = svc.add_record(ui["themes"], {"name": svc.theme_name(text), "values": patch}, "theme")
        return self._ctx.config.update({"ui": {**patch, "themes": themes, "theme_id": theme_id, "preset_id": ""}})

    @bridge
    def export_preset(self, preset_id):
        """Saved presets only; built-in ones are UI data and are duplicated first."""
        preset_id = require_str(preset_id, "preset_id", max_len=40)
        ui = self._ctx.config.get()["ui"]
        record = next((r for r in ui["presets"] if r["id"] == preset_id), None)
        if record is None:
            raise ValidationError("That preset no longer exists")
        path = svc.export_preset(self._ctx.paths.themes_dir, record)
        return {"path": str(path), "name": path.name}

    @bridge
    def import_preset(self, text):
        """Adds the preset to the list and leaves the current look alone."""
        if not isinstance(text, str):
            raise ValidationError("Preset file must be text")
        ui = self._ctx.config.get()["ui"]
        presets, _ = svc.add_record(ui["presets"], svc.parse_preset(text), "preset")
        return self._ctx.config.update({"ui": {"presets": presets}})

    @bridge
    def set_background(self, data):
        """data is the image as base64 text (the UI reads the picked file)."""
        ctx = self._ctx
        name = svc.save_background(ctx.paths.backgrounds_dir, data)
        try:
            config = ctx.config.update({"ui": {"bg_image": name}})
        except Exception:
            svc.remove_backgrounds(ctx.paths.backgrounds_dir, keep=svc.backgrounds_in_use(ctx.config.get()["ui"]))
            raise
        svc.remove_backgrounds(ctx.paths.backgrounds_dir, keep=svc.backgrounds_in_use(config["ui"]))
        return config

    @bridge
    def clear_background(self):
        config = self._ctx.config.update({"ui": {"bg_image": ""}})
        svc.remove_backgrounds(self._ctx.paths.backgrounds_dir, keep=svc.backgrounds_in_use(config["ui"]))
        return config

    def _set_look_background(self, preset_id, name):
        """Puts (or, with name None, removes) bg_image in one saved look. The global background is not touched."""
        pid = require_str(preset_id, "preset_id", max_len=40)
        ctx = self._ctx
        ui = ctx.config.get()["ui"]
        if not any(p["id"] == pid for p in ui["presets"]):
            raise ValidationError("That look does not exist")
        def change(p):
            values = {k: v for k, v in p["values"].items() if k != "bg_image"}
            return {**p, "values": {**values, "bg_image": name} if name else values}
        return ctx.config.update({"ui": {"presets": [change(p) if p["id"] == pid else p for p in ui["presets"]]}})

    @bridge
    def set_look_background(self, preset_id, data):
        """A wallpaper for one saved look (an instance's own look), next to the launcher's main background."""
        ctx = self._ctx
        name = svc.save_background(ctx.paths.backgrounds_dir, data)
        try:
            config = self._set_look_background(preset_id, name)
        except Exception:
            svc.remove_backgrounds(ctx.paths.backgrounds_dir, keep=svc.backgrounds_in_use(ctx.config.get()["ui"]))
            raise
        svc.remove_backgrounds(ctx.paths.backgrounds_dir, keep=svc.backgrounds_in_use(config["ui"]))
        return config

    @bridge
    def clear_look_background(self, preset_id):
        """The look goes back to the launcher's main background."""
        config = self._set_look_background(preset_id, None)
        svc.remove_backgrounds(self._ctx.paths.backgrounds_dir, keep=svc.backgrounds_in_use(config["ui"]))
        return config

    @bridge
    def reset_appearance(self):
        """Back to defaults. Language is not an appearance setting, and saved themes, presets and bindings are the
        player's own work (Prism Layout's groups and notes too), so they stay."""
        keep = ("language", "themes", "presets", "instance_presets", "prismlayout")
        defaults = {k: v for k, v in DEFAULTS["ui"].items() if k not in keep}
        config = self._ctx.config.update({"ui": defaults})
        svc.remove_backgrounds(self._ctx.paths.backgrounds_dir, keep=svc.backgrounds_in_use(config["ui"]))
        return config
