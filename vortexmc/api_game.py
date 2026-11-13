"""Bridge methods for versions, instances, accounts, Java and launching. Mixed into Api."""
from __future__ import annotations

from .api_util import bridge, require_dict, require_int, require_str
from .core.errors import ValidationError
from .core.osutil import open_path
from .core.security import redact_text
from .services.game import GameServices
from .services.instances import HORIZON_MINECRAFT
from .services.risky_settings import require_confirmed
from .services.loader_meta import check_loader


class GameApi:
    _ctx = None   # provided by Api
    _game: GameServices = None  # provided by Api

    def _instance_view(self, data: dict) -> dict:
        view = {**data, "state": self._game.launcher.state(data["id"])}
        if data.get("icon") == "custom":
            view["icon_data"] = self._game.instances.icon_picture(data["id"])   # a small PNG as a data: URL, so lists need no extra call
        if data.get("type") == "horizon":
            view["horizon_subtitle"] = self._game.horizon_channels.subtitle(data)
        return view

    def _not_active(self, instance_id: str) -> None:
        if self._game.launcher.is_active(instance_id):
            raise ValidationError("Stop the game first")

    @bridge
    def list_versions(self, refresh=False):
        return self._game.mojang.list_versions(refresh is True)

    @bridge
    def list_instances(self):
        found, broken = self._game.instances.list()
        return {"instances": [self._instance_view(i) for i in found], "broken": broken}

    @bridge
    def get_instance(self, instance_id):
        return self._instance_view(self._game.instances.get(require_str(instance_id, "instance_id", max_len=64)))

    @bridge
    def create_instance(self, spec):
        spec = require_dict(spec, "spec")
        kind = spec.get("type", "vanilla")
        if kind == "horizon":
            builds = self._game.horizon.builds()
            version = builds[0]["minecraft"] if builds else HORIZON_MINECRAFT
            name = spec.get("name") or "Horizon"
            return self._instance_view(self._game.instances.create(name, version, kind="horizon", channel=spec.get("channel", "nightly")))
        version = require_str(spec.get("mc_version"), "mc_version", max_len=64)
        self._game.mojang.entry(version)
        name = spec.get("name") or version
        loader, build = spec.get("loader") or "", ""
        if loader:
            build = self._game.loaders.meta.resolve(check_loader(loader), version, spec.get("loader_version") or "")["version"]
        return self._instance_view(self._game.instances.create(name, version, spec.get("memory_mb", 4096),
                                                               loader=loader, loader_version=build))

    @bridge
    def update_instance(self, instance_id, patch, confirmed=False):
        """Change instance settings. A custom Java path or raw JVM arguments need confirmed=true (error code confirm_required
        carries the reasons to show); everything else saves at once."""
        iid, patch = require_str(instance_id, "instance_id", max_len=64), require_dict(patch, "patch")
        risks = require_confirmed(patch, self._game.instances.get(iid), confirmed is True)
        if "horizon_build" in patch:
            self._game.horizon_channels.check_build(iid, patch["horizon_build"])
        data = self._game.instances.update(iid, patch)
        for risk in risks:
            self._game.audit.record(f"{risk['field']}_change", instance=iid, value=redact_text(risk["value"])[:120], risky=risk["level"] == "red")
        return self._instance_view(data)

    @bridge
    def set_instance_icon(self, instance_id, key):
        """Pick a built-in icon ('' for the default). The uploaded picture, if any, is kept for a later 'custom'."""
        return self._instance_view(self._game.instances.update(require_str(instance_id, "instance_id", max_len=64), {"icon": key}))

    @bridge
    def upload_instance_icon(self, instance_id, data):
        """Use a picture as this instance's icon. data: base64 PNG (up to 128 KB, 256 px) from the page's canvas."""
        return self._instance_view(self._game.instances.set_icon_picture(require_str(instance_id, "instance_id", max_len=64), data))

    @bridge
    def instance_delete_info(self, instance_id):
        """What the delete dialog needs: size, whether the trash can hold it, and whether a backup exists."""
        return self._game.removal.instance_info(require_str(instance_id, "instance_id", max_len=64))

    @bridge
    def delete_instance(self, instance_id, mode="trash"):
        """mode "trash" (restorable, kept a few days) or "permanent". Returns {mode, trash_id}."""
        instance_id = require_str(instance_id, "instance_id", max_len=64)
        self._not_active(instance_id)
        return self._game.removal.remove_instance(instance_id, require_str(mode, "mode", max_len=16))

    @bridge
    def open_instance_folder(self, instance_id):
        path = self._game.instances.folder(require_str(instance_id, "instance_id", max_len=64))
        open_path(path)
        return str(path)

    @bridge
    def launch_instance(self, instance_id, confirmed=False, quick=None):
        """Starts the game. Red findings stop it (error code launch_blocked) until called again with confirmed=true.
        quick = {kind: "world", folder} | {kind: "server", index} | {kind: "home_server", id} starts straight into it."""
        iid = require_str(instance_id, "instance_id", max_len=64)
        resolved = None
        if quick is not None:
            q = require_dict(quick, "quick")
            resolved = self._game.quickplay.resolve(iid, {k: q.get(k) for k in ("kind", "folder", "index", "id")})
        return self._game.launcher.launch(iid, confirmed is True, resolved)

    @bridge
    def stop_instance(self, instance_id):
        self._game.launcher.stop(require_str(instance_id, "instance_id", max_len=64))
        return True

    @bridge
    def get_console(self, instance_id, after=0):
        return self._game.launcher.console(require_str(instance_id, "instance_id", max_len=64),
                                           require_int(after, "after", 0, 2 ** 53))

    @bridge
    def export_console(self, instance_id):
        return self._game.launcher.export_console(require_str(instance_id, "instance_id", max_len=64))

    @bridge
    def list_java(self):
        return self._game.java.list()

    @bridge
    def install_java(self, major):
        n = require_int(major, "major", 8, 99)
        task = self._ctx.tasks.start(f"Installing Java {n}", lambda t: self._game.java.install(n, t))
        return task.to_dict()

    @bridge
    def remove_java(self, runtime_id):
        self._game.java.remove(require_str(runtime_id, "runtime_id", max_len=128))
        return True
