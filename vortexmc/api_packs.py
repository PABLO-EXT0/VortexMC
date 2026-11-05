"""Bridge methods for the Packs page: resource packs, shader packs, presets, updates. Mixed into Api."""
from __future__ import annotations

import base64
import binascii
import tempfile
from pathlib import Path

from .api_util import bridge, require_str
from .core.errors import ValidationError
from .services.game import GameServices
from .services.pack_engines import OPTIFINE_URL

MAX_DROP = 128 * 1024 ** 2         # larger packs go through the file picker, which does not pass through the webview
MAX_DROP_TEXT = MAX_DROP * 4 // 3 + 8
MAX_IDS = 1000
NAME_LEN = 255
KINDS = ("resourcepack", "shader")
PICK = {"resourcepack": ("Resource packs (*.zip)", "All files (*.*)"), "shader": ("Shader packs (*.zip;*.hshader)", "All files (*.*)")}


def _iid(value) -> str:
    return require_str(value, "instance_id", max_len=64)


def _pack(value) -> str:
    return require_str(value, "pack", max_len=NAME_LEN + 20)


def _kind(value) -> str:
    if value not in KINDS:
        raise ValidationError("kind must be resourcepack or shader")
    return value


def _ids(value) -> list[str]:
    if not isinstance(value, list) or len(value) > MAX_IDS or not all(isinstance(p, str) for p in value):
        raise ValidationError("packs must be a list of pack ids")
    return value


class PacksApi:
    _ctx = None
    _game: GameServices = None

    @bridge
    def packs_view(self, instance_id):
        return self._game.packs.view(_iid(instance_id))

    @bridge
    def pack_thumbnail(self, instance_id, pack):
        """pack.png as a data URL, or null. One at a time, so only rows on screen pay for theirs."""
        return self._game.pack_scan.thumbnail(_iid(instance_id), _pack(pack))

    @bridge
    def set_pack_enabled(self, instance_id, pack, enabled):
        if not isinstance(enabled, bool):
            raise ValidationError("enabled must be true or false")
        return self._game.packs.set_enabled(_iid(instance_id), _pack(pack), enabled)

    @bridge
    def reorder_packs(self, instance_id, packs):
        """Every turned-on resource pack, highest priority first."""
        self._game.packs.reorder(_iid(instance_id), _ids(packs))
        return True

    @bridge
    def remove_pack(self, instance_id, pack):
        """To the trash. Returns the id undo_pack_change takes."""
        iid, games = _iid(instance_id), self._game
        return games.packs.remove(iid, _pack(pack), lambda rel, extra: games.horizon_mods.remove(iid, rel, games.trash, "pack", extra))

    @bridge
    def undo_pack_change(self, instance_id, change_id):
        return self._game.packs.undo(_iid(instance_id), require_str(change_id, "change_id", max_len=48))

    @bridge
    def check_pack_updates(self, instance_id):
        return self._game.pack_updates.check(_iid(instance_id))

    @bridge
    def update_packs(self, instance_id, packs=None):
        """The chosen packs, or all with an update. Runs as a task; undoable."""
        iid, ids, updates = _iid(instance_id), _ids([] if packs is None else packs), self._game.pack_updates
        name = self._game.instances.get(iid)["name"]
        return self._ctx.tasks.start(f"Updating packs in {name}", lambda t: updates.update(iid, ids, t)).to_dict()

    @bridge
    def switch_pack_version(self, instance_id, pack, version_id, force=False):
        iid, pack = _iid(instance_id), _pack(pack)
        version_id, updates = require_str(version_id, "version_id", max_len=64), self._game.pack_updates
        name, force = self._game.instances.get(iid)["name"], force is True
        return self._ctx.tasks.start(f"Changing version in {name}", lambda t: updates.switch(iid, pack, version_id, force, t)).to_dict()

    @bridge
    def add_pack_file(self, instance_id, kind):
        """The system file picker. Returns {id, title}, or null if cancelled."""
        iid, kind = _iid(instance_id), _kind(kind)
        self._game.instances.get(iid)
        path = self._dialog("OPEN", "OPEN_DIALOG", file_types=PICK[kind])
        return self._game.pack_install.add(iid, kind, path, path.name) if path else None

    @bridge
    def add_pack_dropped(self, instance_id, kind, name, data):
        """A dropped file: the UI reads it and sends base64. Only the name's last part is used."""
        iid, kind = _iid(instance_id), _kind(kind)
        name = require_str(name, "name", max_len=NAME_LEN)
        if not isinstance(data, str) or len(data) > MAX_DROP_TEXT:
            raise ValidationError("Dropped packs can be 128 MiB at most. Use Add file for a larger one.")
        try:
            raw = base64.b64decode(data, validate=True)
        except (binascii.Error, ValueError) as e:
            raise ValidationError("The file could not be read") from e
        with tempfile.TemporaryDirectory(dir=self._ctx.paths.tmp_dir, prefix="content-drop-") as work:
            suffix = Path(name.replace("\\", "/")).suffix.lower()
            path = Path(work) / f"dropped{suffix if suffix in ('.zip', '.hshader') else ''}"   # the name decides nothing else
            path.write_bytes(raw)
            return self._game.pack_install.add(iid, kind, path, name)

    @bridge
    def set_active_shader(self, instance_id, pack):
        """pack "" turns shaders off."""
        return self._game.packs.set_active_shader(_iid(instance_id), require_str(pack, "pack", max_len=NAME_LEN + 20, allow_empty=True))

    @bridge
    def save_shader_preset(self, instance_id, name):
        return self._game.packs.save_preset(_iid(instance_id), require_str(name, "name", max_len=120))

    @bridge
    def apply_shader_preset(self, instance_id, preset_id):
        return self._game.packs.apply_preset(_iid(instance_id), require_str(preset_id, "preset_id", max_len=32))

    @bridge
    def restore_shader_preset(self, instance_id):
        """What was active before the last preset, once."""
        return self._game.packs.restore_preset(_iid(instance_id))

    @bridge
    def delete_shader_preset(self, instance_id, preset_id):
        iid = _iid(instance_id)
        self._game.packs.presets.delete(self._game.instances.get(iid), require_str(preset_id, "preset_id", max_len=32))
        return True

    @bridge
    def shader_engine_offer(self, instance_id):
        """What the no-shader-loader banner offers. Asks Modrinth, cached, so it is separate from packs_view."""
        instance = self._game.instances.get(_iid(instance_id))
        return {**self._game.pack_engines.lookup(instance), "optifine_url": OPTIFINE_URL}

    @bridge
    def install_shader_engine(self, instance_id):
        iid, updates = _iid(instance_id), self._game.pack_updates
        return self._ctx.tasks.start(f"Adding Iris to {self._game.instances.get(iid)['name']}", lambda t: updates.install_engine(iid, t)).to_dict()
