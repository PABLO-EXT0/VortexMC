"""Bridge methods for the mod manager: list, turn on/off, delete, updates, version switch, undo. Mixed into Api."""
from __future__ import annotations

from urllib.parse import quote

from .api_util import bridge, require_str
from .core.errors import ValidationError
from .services.game import GameServices

MAX_PATHS = 500


def _iid(value) -> str:
    return require_str(value, "instance_id", max_len=64)


def _path(value) -> str:
    return require_str(value, "path", max_len=200)


class ModsApi:
    _ctx = None
    _game: GameServices = None
    _shots_token = ""   # the UI server's window token, set by main (api_media.py); pictures are served only under it

    @bridge
    def list_mods(self, instance_id):
        """Everything in the mods folder, problems found from the jars' own metadata, and undoable changes."""
        iid = _iid(instance_id)
        data = self._game.mods.list(iid)
        for row in data["mods"]:      # each mod's own picture, read from its jar when the page asks (core/uiserver.py /modicon)
            row["icon"] = f"/modicon/{self._shots_token}/{quote(iid, safe='')}/{quote(row['file'], safe='')}" if self._shots_token else ""
        return data

    @bridge
    def set_mod_enabled(self, instance_id, path, enabled):
        if not isinstance(enabled, bool):
            raise ValidationError("enabled must be true or false")
        return self._game.mods.toggle(_iid(instance_id), _path(path), enabled)

    @bridge
    def remove_mod(self, instance_id, path):
        """Delete a mod. Returns the change id; undo_mod_change puts it back."""
        return self._game.mods.delete(_iid(instance_id), _path(path))

    @bridge
    def undo_mod_change(self, instance_id, change_id):
        return self._game.mods.undo(_iid(instance_id), require_str(change_id, "change_id", max_len=40))

    @bridge
    def check_mod_updates(self, instance_id):
        """Newer builds for the mods VortexMC installed (asks Modrinth/CurseForge, cached)."""
        return self._game.mod_updates.check(_iid(instance_id))

    @bridge
    def update_mods(self, instance_id, paths=None):
        """Update the chosen mods, or every mod with an update when paths is empty. Runs as a task; undoable."""
        paths = [] if paths is None else paths
        if not isinstance(paths, list) or len(paths) > MAX_PATHS or not all(isinstance(p, str) for p in paths):
            raise ValidationError("paths must be a list of mod paths")
        iid, updates = _iid(instance_id), self._game.mod_updates
        name = self._game.instances.get(iid)["name"]
        return self._ctx.tasks.start(f"Updating mods in {name}", lambda t: updates.update(iid, paths, t)).to_dict()

    @bridge
    def switch_mod_version(self, instance_id, path, version_id, force=False):
        """Install another build of a mod (older or newer) in place of the current one. Runs as a task; undoable."""
        iid, path = _iid(instance_id), _path(path)
        version_id = require_str(version_id, "version_id", max_len=64)
        games = self._game
        entry = games.content.store.read(iid).get(path)
        if not entry or not entry.get("project_id"):
            raise ValidationError("Only mods installed through VortexMC can switch version")
        games.mods._instance(iid)
        label = f"Changed version of {entry.get('title') or path}"
        content, force = games.content, force is True
        task = self._ctx.tasks.start(f"Changing version in {games.instances.get(iid)['name']}", lambda t: content.install(
            iid, entry["source"], entry["project_id"], "mod", version_id, "", force, t, label))
        return task.to_dict()
