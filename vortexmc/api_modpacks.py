"""Bridge methods for modpacks: pick or download, review, install as a new instance, update, export. Mixed into Api.

The UI only ever holds a handle for an archive and an instance id; it never supplies a file path or a download URL.
"""
from __future__ import annotations

from pathlib import Path

from .api_util import bridge, require_dict, require_str
from .core.errors import ValidationError
from .services.game import GameServices

MAX_OPTIONAL = 500


def _handle(value) -> str:
    return require_str(value, "handle", max_len=32)


def _iid(value) -> str:
    return require_str(value, "instance_id", max_len=64)


def _text(d: dict, key: str, n: int) -> str:
    v = d.get(key, "")
    if not isinstance(v, str) or len(v) > n:
        raise ValidationError(f"{key} must be text of up to {n} characters")
    return v.strip()


class ModpacksApi:
    _ctx = None   # provided by Api
    _game: GameServices = None  # provided by Api
    _window = None  # set by main once the window exists; None in tests

    @bridge
    def pick_modpack_file(self):
        """Ask the player for a .mrpack/.zip with the system file dialog. Returns {handle, name, size}, or null if cancelled."""
        window = self._window
        if window is None:
            raise ValidationError("Choosing a file is not available here.")
        import webview   # late: tests and tooling never need a GUI backend

        kind = getattr(getattr(webview, "FileDialog", None), "OPEN", None) or webview.OPEN_DIALOG
        chosen = window.create_file_dialog(kind, allow_multiple=False,
                                           file_types=("Modpacks (*.mrpack;*.zip)", "All files (*.*)"))
        if not chosen:
            return None
        return self._game.modpacks.pick(Path(chosen[0]))

    @bridge
    def fetch_modpack(self, source, project_id, version_id):
        """Download one version of a Modrinth/CurseForge modpack for review. Returns {handle, task}."""
        handle, run = self._game.modpacks.fetch(require_str(source, "source", max_len=16),
                                                require_str(project_id, "project_id", max_len=64), require_str(version_id, "version_id", max_len=64))
        task = self._ctx.tasks.start("Downloading the modpack", run)
        return {"handle": handle, "task": task.to_dict()}

    @bridge
    def review_modpack(self, handle):
        """What a pack contains and what could go wrong: Minecraft/loader, files, hosts, programs, skipped files."""
        return self._game.modpacks.review(_handle(handle))

    @bridge
    def discard_modpack(self, handle):
        self._game.modpacks.discard(_handle(handle))
        return True

    @bridge
    def install_modpack(self, handle, options):
        """Create an instance from a reviewed pack. options: name, optional (paths), accept_skipped, accept_programs.
        Returns {instance, task}; a failed or cancelled install removes the new instance."""
        o = require_dict(options, "options")
        optional = o.get("optional", [])
        if not isinstance(optional, list) or len(optional) > MAX_OPTIONAL or not all(isinstance(p, str) for p in optional):
            raise ValidationError("optional must be a list of file paths")
        clean = {"name": _text(o, "name", 64), "optional": optional,
                 "accept_skipped": o.get("accept_skipped") is True, "accept_programs": o.get("accept_programs") is True}
        instance, run = self._game.modpacks.prepare_install(_handle(handle), clean)
        task = self._ctx.tasks.start(f"Installing {instance['name']}", run)
        return {"instance": {**instance, "state": self._game.launcher.state(instance["id"])}, "task": task.to_dict()}

    @bridge
    def get_modpack_info(self, instance_id):
        """The modpack an instance was installed from (name, version, source), or null."""
        return self._game.modpacks.info(_iid(instance_id))

    @bridge
    def check_modpack_update(self, instance_id):
        return self._game.modpack_updates.check(_iid(instance_id))

    @bridge
    def update_modpack(self, instance_id, version_id):
        """Move an instance to another version of its modpack (newer or older). Runs as a task; undoable."""
        iid, vid = _iid(instance_id), require_str(version_id, "version_id", max_len=64)
        updates = self._game.modpack_updates
        name = self._game.instances.get(iid)["name"]
        return self._ctx.tasks.start(f"Updating {name}", lambda t: updates.update(iid, vid, t)).to_dict()

    @bridge
    def preview_modpack_export(self, instance_id, options):
        """What an export would contain and what it would leave out."""
        return self._game.exporter.preview(_iid(instance_id), self._export_options(options))

    @bridge
    def export_modpack(self, instance_id, options):
        """Write a .mrpack or CurseForge zip into the exports folder. Runs as a task."""
        iid, opts = _iid(instance_id), self._export_options(options)
        exporter = self._game.exporter
        name = self._game.instances.get(iid)["name"]
        return self._ctx.tasks.start(f"Exporting {name}", lambda t: exporter.write(iid, opts, t)).to_dict()

    @staticmethod
    def _export_options(options) -> dict:
        o = require_dict(options, "options")
        return {"format": o.get("format", "mrpack"), "name": _text(o, "name", 64), "version": _text(o, "version", 32),
                "summary": _text(o, "summary", 300), "author": _text(o, "author", 64),
                "include_other": o.get("include_other") is True, "include_configs": o.get("include_configs") is not False}
