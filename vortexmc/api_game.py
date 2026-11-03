"""Bridge methods for versions, instances, accounts, Java and launching. Mixed into Api."""
from __future__ import annotations

from .api_util import bridge, require_dict, require_int, require_str
from .core.errors import ValidationError
from .core.osutil import open_path
from .services.game import GameServices
from .services.instances import HORIZON_MINECRAFT


class GameApi:
    _ctx = None   # provided by Api
    _game: GameServices = None  # provided by Api

    def _instance_view(self, data: dict) -> dict:
        return {**data, "state": self._game.launcher.state(data["id"])}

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
            return self._instance_view(self._game.instances.create(name, version, kind="horizon"))
        version = require_str(spec.get("mc_version"), "mc_version", max_len=64)
        self._game.mojang.entry(version)
        name = spec.get("name") or version
        return self._instance_view(self._game.instances.create(name, version, spec.get("memory_mb", 4096)))

    @bridge
    def update_instance(self, instance_id, patch):
        return self._instance_view(self._game.instances.update(
            require_str(instance_id, "instance_id", max_len=64), require_dict(patch, "patch")))

    @bridge
    def delete_instance(self, instance_id):
        instance_id = require_str(instance_id, "instance_id", max_len=64)
        self._not_active(instance_id)
        self._game.instances.delete(instance_id)
        return True

    @bridge
    def open_instance_folder(self, instance_id):
        path = self._game.instances.folder(require_str(instance_id, "instance_id", max_len=64))
        open_path(path)
        return str(path)

    @bridge
    def launch_instance(self, instance_id):
        return self._game.launcher.launch(require_str(instance_id, "instance_id", max_len=64))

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
    def list_accounts(self):
        return self._game.accounts.list()

    @bridge
    def add_offline_account(self, name):
        return self._game.accounts.add_offline(require_str(name, "name", max_len=32).strip())

    @bridge
    def remove_account(self, account_id):
        return self._game.accounts.remove(require_str(account_id, "account_id", max_len=64))

    @bridge
    def set_active_account(self, account_id):
        return self._game.accounts.set_active(require_str(account_id, "account_id", max_len=64))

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
