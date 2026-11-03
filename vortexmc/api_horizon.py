"""Bridge methods for Horizon: builds, resources, instance mods and the dedicated server."""
from __future__ import annotations

from .api_util import bridge, require_dict, require_int, require_str
from .core.errors import ValidationError
from .core.osutil import open_path
from .services.game import GameServices

PICK_KINDS = {"folder", "jar"}


class HorizonApi:
    _ctx = None   # provided by Api
    _game: GameServices = None  # provided by Api

    @bridge
    def horizon_status(self):
        return self._game.horizon.status()

    @bridge
    def horizon_check_update(self):
        release = self._game.horizon.latest()
        installed = any(b["id"] == release.id for b in self._game.horizon.builds())
        return {"id": release.id, "title": release.title, "installed": installed}

    @bridge
    def horizon_install(self):
        return self._ctx.tasks.start("Installing Horizon", self._game.horizon.install).to_dict()

    @bridge
    def horizon_remove_build(self, build_id):
        self._game.horizon.remove(require_str(build_id, "build_id", max_len=64))
        return True

    @bridge
    def horizon_prepare(self, spec):
        spec = require_dict(spec, "spec")
        folder = require_str(spec.get("minecraft_dir", ""), "minecraft_dir", allow_empty=True)
        jar = require_str(spec.get("server_jar", ""), "server_jar", allow_empty=True)
        return self._ctx.tasks.start("Preparing Horizon", lambda t: self._game.horizon.prepare(
            t, minecraft_dir=folder, server_jar=jar)).to_dict()

    @bridge
    def pick_path(self, kind):
        """A native file dialog. Empty when cancelled or when no window can show one."""
        if kind not in PICK_KINDS:
            raise ValidationError("Unknown picker")
        import webview
        if not webview.windows:
            return ""
        window = webview.windows[0]
        if kind == "folder":
            found = window.create_file_dialog(webview.FOLDER_DIALOG)
        else:
            found = window.create_file_dialog(webview.OPEN_DIALOG, file_types=("Java archive (*.jar)",))
        return str(found[0]) if found else ""

    @bridge
    def horizon_mods(self, instance_id):
        folder = self._game.instances.folder(require_str(instance_id, "instance_id", max_len=64))
        return self._game.horizon.mods(folder)

    @bridge
    def open_horizon_mods(self, instance_id):
        folder = self._game.instances.folder(require_str(instance_id, "instance_id", max_len=64)) / "horizon-mods"
        folder.mkdir(parents=True, exist_ok=True)
        open_path(folder)
        return str(folder)

    @bridge
    def horizon_server_status(self):
        return self._game.horizon_server.status()

    @bridge
    def horizon_server_setup(self, spec):
        spec = require_dict(spec, "spec")
        return self._game.horizon_server.setup(
            eula=spec.get("eula") is True, world=require_str(spec.get("world"), "world", max_len=48),
            port=require_int(spec.get("port", 25565), "port", 1, 65535), offline=spec.get("offline") is True)

    @bridge
    def horizon_server_start(self):
        return self._ctx.tasks.start("Starting the Horizon server", lambda _: self._game.horizon_server.start(),
                                     cancellable=False).to_dict()

    @bridge
    def horizon_server_stop(self):
        return self._ctx.tasks.start("Stopping the Horizon server", lambda _: self._game.horizon_server.stop(),
                                     cancellable=False).to_dict()

    @bridge
    def horizon_server_logs(self):
        return self._game.horizon_server.logs()

    @bridge
    def horizon_server_command(self, text):
        return self._game.horizon_server.command(require_str(text, "text", max_len=1000))
