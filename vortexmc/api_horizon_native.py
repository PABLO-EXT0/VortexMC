"""Bridge methods for Horizon's own mods and the native build. No method here can start a compile without the token that
only `horizon_native_confirm` hands out, and that takes a review made from the files on disk."""
from __future__ import annotations

import base64
import binascii
import tempfile
from pathlib import Path

from .api_util import bridge, require_str
from .core.errors import ValidationError
from .services.game import GameServices
from .services.horizon_build import MIXINS_DEFAULT
from .services.horizon_bundle import KINDS, MAX_FILE
from .services.horizon_registry import KIND_EXT

ID_LEN = 64
TOKEN_LEN = 128
FILE_LEN = 128
MAX_DROP_TEXT = (MAX_FILE * 4) // 3 + 8


class HorizonNativeApi:
    _ctx = None    # provided by Api
    _game: GameServices = None   # provided by Api
    _window = None

    def _id(self, value) -> str:
        return require_str(value, "instance_id", max_len=ID_LEN)

    def _dialog(self, kind_name: str, fallback: str, **extra):
        window = self._window
        if window is None:
            raise ValidationError("Choosing a file is not available here.")
        import webview   # late: tests and tooling never need a GUI backend

        kind = getattr(getattr(webview, "FileDialog", None), kind_name, None) or getattr(webview, fallback)
        chosen = window.create_file_dialog(kind, allow_multiple=False, **extra)
        return Path(chosen[0]) if chosen else None

    def _added(self, instance_id: str, info) -> dict:
        self._game.audit.record("horizon_mod_installed", instance=instance_id, mod=info.id, sha256=info.sha256[:16], source="local")
        return {"id": info.id, "kind": info.kind, "version": info.version}

    @bridge
    def horizon_native_view(self, instance_id):
        return self._game.horizon_native.view(self._id(instance_id))

    @bridge
    def horizon_native_add_file(self, instance_id):
        """The system file picker. Returns what was added, or null if cancelled."""
        instance_id = self._id(instance_id)
        store = self._game.horizon_native.mod_store(instance_id)
        path = self._dialog("OPEN", "OPEN_DIALOG", file_types=("Horizon mods (*.hnmod;*.hmod;*.hpack;*.hshader)", "All files (*.*)"))
        return self._added(instance_id, store.add(path, {"source": "local"})) if path else None

    @bridge
    def horizon_native_add_folder(self, instance_id):
        """An unpacked .hnmod or a mod's source folder. Returns what was added, or null if cancelled."""
        instance_id = self._id(instance_id)
        store = self._game.horizon_native.mod_store(instance_id)
        path = self._dialog("FOLDER", "FOLDER_DIALOG")
        return self._added(instance_id, store.add_folder(path, MIXINS_DEFAULT)) if path else None

    @bridge
    def horizon_native_add_dropped(self, instance_id, name, data):
        """A dropped file: the UI reads it and sends base64. Only the name's last part and extension are used."""
        instance_id = self._id(instance_id)
        store = self._game.horizon_native.mod_store(instance_id)
        suffix = Path(require_str(name, "name", max_len=FILE_LEN)).suffix.lower()
        if "/" in name or "\\" in name or suffix not in KINDS:
            raise ValidationError("VortexMC reads .hmod, .hnmod, .hpack and .hshader files")
        if not isinstance(data, str) or len(data) > MAX_DROP_TEXT:
            raise ValidationError("Mod files can be 64 MiB at most")
        try:
            raw = base64.b64decode(data, validate=True)
        except (binascii.Error, ValueError) as e:
            raise ValidationError("The file could not be read") from e
        with tempfile.TemporaryDirectory(dir=self._ctx.paths.tmp_dir, prefix="horizon-drop-") as work:
            path = Path(work) / f"dropped{suffix}"   # the name decides nothing: the file says what it is
            path.write_bytes(raw)
            return self._added(instance_id, store.add(path, {"source": "local"}))

    @bridge
    def horizon_native_toggle(self, instance_id, file, on):
        if not isinstance(on, bool):
            raise ValidationError("on must be true or false")
        native = self._game.horizon_native
        store = native.mod_store(self._id(instance_id)) if on else native.store(self._id(instance_id))   # turning off is always allowed
        store.toggle(require_str(file, "file", max_len=FILE_LEN), on)
        return True

    @bridge
    def horizon_native_remove(self, instance_id, file):
        """To the trash, with the instance's other deletions."""
        instance_id = self._id(instance_id)
        file = require_str(file, "file", max_len=FILE_LEN)
        store = self._game.horizon_native.store(instance_id)
        path = store.path_of(file)
        item = self._game.trash.put(kind="mod", source=path, label=path.name, instance_id=instance_id)
        store.forget(file, path)
        return item

    @bridge
    def horizon_native_review(self, instance_id):
        return self._game.horizon_native.review(self._id(instance_id))

    @bridge
    def horizon_native_confirm(self, review_id, shown, accepted):
        return self._game.horizon_native.confirm(require_str(review_id, "review_id", max_len=TOKEN_LEN),
                                                 require_str(shown, "fingerprint", max_len=TOKEN_LEN), accepted)

    @bridge
    def horizon_native_build(self, instance_id, token):
        self._game.sessions.require_owner()
        return self._game.horizon_native.start(self._id(instance_id), require_str(token, "token", max_len=TOKEN_LEN), self._ctx.tasks)

    @bridge
    def horizon_native_log(self, instance_id):
        return self._game.horizon_native.log_tail(self._id(instance_id))

    # --- build channels ---
    @bridge
    def horizon_instance_builds(self, instance_id):
        return self._game.horizon_channels.builds(self._id(instance_id))

    @bridge
    def horizon_channel_status(self, instance_id, force=False):
        return self._game.horizon_channels.status(self._id(instance_id), force is True)

    @bridge
    def horizon_update_instance(self, instance_id):
        instance_id = self._id(instance_id)
        self._game.sessions.require_owner()
        return self._ctx.tasks.start("Updating Horizon", lambda task: self._game.horizon_channels.update(instance_id, task)).to_dict()

    @bridge
    def horizon_native_base_status(self, instance_id):
        return self._game.horizon_channels.base_status(self._id(instance_id))

    @bridge
    def horizon_native_move_base(self, instance_id, confirmed):
        """Moves a Native instance to the newest Horizon. The next build starts from there. Needs confirmed=true."""
        instance_id = self._id(instance_id)
        if confirmed is not True:
            raise ValidationError("Confirm the move first: the game has to be rebuilt")
        self._game.horizon_native.mod_store(instance_id)
        self._game.sessions.require_owner()
        return self._ctx.tasks.start("Updating Horizon", lambda task: self._game.horizon_channels.move_base(instance_id, task)).to_dict()

    @bridge
    def horizon_convert_instance(self, instance_id, confirmed):
        """A new instance on the other channel with this one's worlds and settings. Needs confirmed=true."""
        instance_id = self._id(instance_id)
        if confirmed is not True:
            raise ValidationError("Confirm the conversion first")
        return self._ctx.tasks.start("Converting the instance", lambda task: self._game.horizon_channels.convert(instance_id, task)).to_dict()

    @bridge
    def horizon_registry_search(self, query, kind):
        query = require_str(query, "query", max_len=100, allow_empty=True)
        kind = require_str(kind, "kind", max_len=16, allow_empty=True)
        if kind and kind not in KIND_EXT:
            raise ValidationError("Unknown kind")
        return self._game.horizon_native.registry_search(query, kind)

    @bridge
    def horizon_registry_install(self, instance_id, project_id):
        instance_id, project_id = self._id(instance_id), require_str(project_id, "project_id", max_len=64)
        self._game.horizon_native.mod_store(instance_id)
        return self._ctx.tasks.start("Installing a Horizon mod", lambda task: self._game.horizon_native.registry_install(instance_id, project_id, task)).to_dict()
