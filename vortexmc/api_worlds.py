"""Bridge methods for worlds and backups. Mixed into Api. The UI sends world folder names and backup ids that the
backend listed; every one is checked again against the disk before it is used."""
from __future__ import annotations

from .api_util import bridge, require_str
from .core.osutil import open_path
from .services.game import GameServices


class WorldsApi:
    _ctx = None   # provided by Api
    _game: GameServices = None  # provided by Api

    def _wid(self, instance_id) -> str:
        instance_id = require_str(instance_id, "instance_id", max_len=64)
        self._game.instances.get(instance_id)
        return instance_id

    @bridge
    def list_worlds(self, instance_id):
        """Worlds in the instance's saves folder, newest first: title, mode, version, size and a small icon."""
        return self._game.worlds.list(self._wid(instance_id))

    @bridge
    def open_world_folder(self, instance_id, world):
        path = self._game.worlds.path(self._wid(instance_id), world)
        open_path(path)
        return path.name

    @bridge
    def world_delete_info(self, instance_id, world):
        """Size, whether the trash can hold it, and whether a backup of this world exists."""
        return self._game.removal.world_info(self._wid(instance_id), world)

    @bridge
    def delete_world(self, instance_id, world, mode="trash"):
        """Refused while the game runs. Since P10 every world goes to the world trash whatever the mode ("permanent" is
        kept for old callers); returns {mode, trash_id, world_trash: True}. Deleting for good happens in Trash > Worlds."""
        return self._game.removal.remove_world(self._wid(instance_id), world, require_str(mode, "mode", max_len=16))

    @bridge
    def backup_world(self, instance_id, world):
        """Zip one world into backups/. Runs as a task; refused while the game runs."""
        iid = self._wid(instance_id)
        folder = self._game.worlds.path(iid, world).name
        backups = self._game.backups
        return self._ctx.tasks.start(f"Backing up {folder}", lambda t: backups.create_world(iid, folder, t)).to_dict()

    @bridge
    def backup_instance(self, instance_id):
        """Zip the whole game folder (mods, configs, worlds, options) into backups/. Runs as a task."""
        iid = self._wid(instance_id)
        name = self._game.instances.get(iid)["name"]
        backups = self._game.backups
        return self._ctx.tasks.start(f"Backing up {name}", lambda t: backups.create_instance(iid, t)).to_dict()

    @bridge
    def list_backups(self, instance_id):
        return self._game.backups.list(self._wid(instance_id))

    @bridge
    def restore_backup(self, instance_id, backup_id):
        """Restore as something new: a world becomes 'Name (restored)', an instance becomes a new instance.
        Returns {kind, name, new_instance_id|None, task}."""
        iid = self._wid(instance_id)
        backups = self._game.backups
        plan = backups.prepare_restore(iid, require_str(backup_id, "backup_id", max_len=40))
        task = self._ctx.tasks.start(f"Restoring {plan['name']}", lambda t: backups.run_restore(plan, t))
        return {"kind": plan["kind"], "name": plan["name"], "new_instance_id": plan.get("new_id"), "task": task.to_dict()}

    @bridge
    def delete_backup(self, instance_id, backup_id):
        self._game.backups.delete(self._wid(instance_id), require_str(backup_id, "backup_id", max_len=40))
        return True

    @bridge
    def open_backups_folder(self, instance_id):
        folder = self._game.backups.folder(self._wid(instance_id))
        folder.mkdir(parents=True, exist_ok=True)
        open_path(folder)
        return str(folder)
