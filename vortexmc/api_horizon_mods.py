"""Bridge methods for Horizon's registry, updates, mod sets, packs and config files. None of them can start a compile: installing
and updating only place files, and a native build still needs `horizon_native_build` with its one-use token."""
from __future__ import annotations

from .api_util import bridge, require_str
from .core.errors import ValidationError
from .core.osutil import open_path
from .services.game import GameServices
from .services.horizon_browser import SORTS
from .services.horizon_mods import MAX_BATCH
from .services.horizon_registry import KIND_EXT

ID_LEN = 64
FILE_LEN = 128
SHORT = 80


def _shared(task, work):
    """Runs `work` and lets the UI read what it returned."""
    task.public = work()
    return task.public


class HorizonModsApi:
    _ctx = None    # provided by Api
    _game: GameServices = None   # provided by Api

    def _hid(self, value) -> str:
        return require_str(value, "instance_id", max_len=ID_LEN)

    def _not_while_running(self, instance_id: str) -> None:
        if self._game.launcher.is_active(instance_id):
            raise ValidationError("Stop the game first")

    @staticmethod
    def _names(value, what: str, limit: int, length: int) -> list[str]:
        if not isinstance(value, list) or not value or len(value) > limit:
            raise ValidationError(f"Pick some {what} first")
        return [require_str(v, what, max_len=length) for v in value]

    # --- registry ---
    @bridge
    def horizon_registry_search(self, instance_id, query, kind, category="", sort="downloads"):
        query = require_str(query, "query", max_len=100, allow_empty=True)
        kind = require_str(kind, "kind", max_len=16, allow_empty=True)
        category = require_str(category, "category", max_len=32, allow_empty=True)
        if (kind and kind not in KIND_EXT) or sort not in SORTS:
            raise ValidationError("Unknown filter")
        return self._game.horizon_mods.search(self._hid(instance_id), query, kind, category, sort)

    @bridge
    def horizon_registry_project(self, instance_id, project_id):
        return self._game.horizon_mods.detail(self._hid(instance_id), require_str(project_id, "project_id", max_len=ID_LEN))

    @bridge
    def horizon_registry_install(self, instance_id, project_ids):
        """Installs the list. Native mods then wait for one prepare run, whatever the number; nothing builds here."""
        instance_id = self._hid(instance_id)
        self._game.horizon_native.mod_store(instance_id)
        ids = self._names(project_ids, "mods", MAX_BATCH, ID_LEN)
        return self._ctx.tasks.start("Installing Horizon mods", lambda task: _shared(task, lambda: self._game.horizon_mods.install(instance_id, ids, task))).to_dict()

    # --- updates ---
    @bridge
    def horizon_check_updates(self, instance_id):
        return self._game.horizon_mods.check_updates(self._hid(instance_id))

    @bridge
    def horizon_update_mods(self, instance_id, files=None):
        """All of them with null. One rollback takes the whole run back."""
        instance_id = self._hid(instance_id)
        chosen = None if files is None else self._names(files, "mods", MAX_BATCH, FILE_LEN)
        self._game.horizon_native.mod_store(instance_id)
        return self._ctx.tasks.start("Updating Horizon mods", lambda task: _shared(task, lambda: self._game.horizon_mods.update(instance_id, chosen, task))).to_dict()

    @bridge
    def horizon_rollback_mods(self, instance_id, change_id):
        return self._game.horizon_mods.rollback(self._hid(instance_id), require_str(change_id, "change_id", max_len=40))

    @bridge
    def horizon_reveal_mod(self, instance_id, file):
        folder = self._game.horizon_mods.reveal(self._hid(instance_id), require_str(file, "file", max_len=FILE_LEN))
        open_path(folder)
        return True

    # --- mod sets ---
    @bridge
    def horizon_sets(self, instance_id):
        return self._game.horizon_sets.list(self._hid(instance_id))

    @bridge
    def horizon_set_save(self, instance_id, name):
        return self._game.horizon_sets.save(self._hid(instance_id), require_str(name, "name", max_len=SHORT))

    @bridge
    def horizon_set_remove(self, instance_id, set_id):
        self._game.horizon_sets.remove(self._hid(instance_id), require_str(set_id, "set_id", max_len=16))
        return True

    @bridge
    def horizon_set_switch(self, instance_id, set_id):
        return self._game.horizon_sets.switch(self._hid(instance_id), require_str(set_id, "set_id", max_len=16))

    @bridge
    def horizon_set_undo(self, instance_id):
        return self._game.horizon_sets.undo(self._hid(instance_id))

    # --- modpacks ---
    @bridge
    def horizon_pack_review(self, instance_id, project_id):
        """Downloads and checks a listed pack as a task. The task's result is the review; nothing is installed."""
        instance_id, project_id = self._hid(instance_id), require_str(project_id, "project_id", max_len=ID_LEN)
        self._game.horizon_native.mod_store(instance_id)
        return self._ctx.tasks.start("Reading a modpack", lambda task: _shared(task, lambda: self._game.horizon_packs.review_registry(instance_id, project_id, task))).to_dict()

    @bridge
    def horizon_pack_install(self, instance_id, handle, confirmed):
        instance_id, handle = self._hid(instance_id), require_str(handle, "handle", max_len=SHORT)
        if confirmed is not True:
            raise ValidationError("Review the pack first")
        self._not_while_running(instance_id)
        self._game.horizon_packs._entry(handle, instance_id)
        return self._ctx.tasks.start("Installing a modpack", lambda task: _shared(task, lambda: self._game.horizon_packs.install(instance_id, handle, task))).to_dict()

    @bridge
    def horizon_pack_discard(self, handle):
        self._game.horizon_packs.discard(require_str(handle, "handle", max_len=SHORT))
        return True

    @bridge
    def horizon_pack_export_plan(self, instance_id):
        return self._game.horizon_packs.export_plan(self._hid(instance_id))

    @bridge
    def horizon_pack_export(self, instance_id, version, with_settings):
        return self._game.horizon_packs.export(self._hid(instance_id), require_str(version, "version", max_len=32), with_settings is True)

    # --- config files ---
    @bridge
    def horizon_configs(self, instance_id):
        return self._game.horizon_config.list(self._hid(instance_id))

    @bridge
    def horizon_config_read(self, instance_id, file):
        return self._game.horizon_config.read(self._hid(instance_id), file)

    @bridge
    def horizon_config_write(self, instance_id, file, text, sha):
        return self._game.horizon_config.write(self._hid(instance_id), file, text, sha)

    @bridge
    def horizon_config_undo(self, instance_id, file, backup):
        return self._game.horizon_config.undo(self._hid(instance_id), file, backup)
