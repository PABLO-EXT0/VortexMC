"""Bridge methods for importing from other launchers. The page holds source ids and never sends a path."""
from __future__ import annotations

from pathlib import Path

from .api_util import bridge, require_dict, require_str
from .core.errors import ValidationError
from .services.game import GameServices

FLAGS = ("confirmed", "accept_programs", "use_args", "use_java", "identify", "move", "prepare")


def _sid(value) -> str:
    return require_str(value, "source_id", max_len=32)


class ImportApi:
    _ctx = None   # provided by Api
    _game: GameServices = None  # provided by Api
    _window = None  # set by main once the window exists; None in tests

    @bridge
    def list_import_sources(self):
        """Instances of other launchers in the standard places. Metadata only. Returns {sources}."""
        return self._game.importers.sources()

    @bridge
    def pick_import_folder(self):
        """System folder dialog. Returns {sources} for what the folder holds, or null if cancelled."""
        window = self._window
        if window is None:
            raise ValidationError("Choosing a folder is not available here.")
        import webview   # late: tests and tooling never need a GUI backend

        kind = getattr(getattr(webview, "FileDialog", None), "FOLDER", None) or webview.FOLDER_DIALOG
        chosen = window.create_file_dialog(kind, allow_multiple=False)
        return self._game.importers.add_folder(Path(chosen[0])) if chosen else None

    @bridge
    def review_source_import(self, source_id):
        """Scan the source and return what the review screen shows. Nothing is copied."""
        return self._game.importers.review(_sid(source_id))

    @bridge
    def install_source_import(self, source_id, options):
        """Create a NEW instance from a reviewed source. options: name, mc_version, categories, and the flags in FLAGS.
        Returns {instance, task}. The task's public result says what was copied."""
        o = require_dict(options, "options")
        for key in ("name", "mc_version"):
            if not isinstance(o.get(key, ""), str) or len(o.get(key, "")) > 64:
                raise ValidationError(f"{key} must be text of up to 64 characters")
        cats = o.get("categories")
        if not isinstance(cats, list) or len(cats) > 16 or not all(isinstance(c, str) and len(c) <= 32 for c in cats):
            raise ValidationError("categories must be a short list of names")
        clean = {"name": o.get("name", "").strip(), "mc_version": o.get("mc_version", "").strip(), "categories": cats,
                 **{k: o.get(k) is True for k in FLAGS}}
        if "loader" in o:      # "" = vanilla, so "absent" and "empty" mean different things
            for key in ("loader", "loader_version"):
                if not isinstance(o.get(key, ""), str) or len(o.get(key, "")) > 64:
                    raise ValidationError(f"{key} must be text of up to 64 characters")
            clean.update(loader=o["loader"], loader_version=o.get("loader_version", ""))
        instance, run = self._game.importers.prepare_install(_sid(source_id), clean)
        task = self._ctx.tasks.start(f"Importing {instance['name']}", run)
        return {"instance": {**instance, "state": self._game.launcher.state(instance["id"])}, "task": task.to_dict()}

    @bridge
    def discard_source_import(self, source_id):
        """Forget a review the person walked away from."""
        self._game.importers.discard(_sid(source_id))
        return True
