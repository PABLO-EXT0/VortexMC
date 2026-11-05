"""Named shader presets: a pack plus a copy of its settings file, kept per instance in `.vortex/shader-presets/`.

Applying one first keeps what was there in `_previous.json`, so one step puts the old pack and settings back. The files are on
disk, so they are checked when read: a preset can only name a pack that a listing of shaderpacks/ still finds.
"""
from __future__ import annotations

import re
import time
import uuid
from pathlib import Path

from ..core.errors import NotFoundError, ValidationError
from ..core.fsutil import read_json, write_json
from ..core.security import safe_join
from ..core.textconfig import LATIN1, read_text, write_text
from .pack_engines import BACKUPS, Engines
from .pack_meta import clean_text

FOLDER = ".vortex/shader-presets"
PREVIOUS = "_previous.json"
MAX_PRESETS = 40
MAX_SETTINGS = 256 * 1024
MAX_NAME = 60
ID = re.compile(r"^[0-9a-f]{12}\Z")


def _valid(data: object) -> dict | None:
    if not isinstance(data, dict) or not isinstance(data.get("pack"), str) or not isinstance(data.get("settings"), str):
        return None
    return data if len(data["settings"]) <= MAX_SETTINGS and "/" not in data["pack"] and "\\" not in data["pack"] else None


class ShaderPresets:
    def __init__(self, engines: Engines):
        self.engines = engines

    def _root(self, game: Path) -> Path:
        return safe_join(game, FOLDER)

    def _read_settings(self, game: Path, pack: str) -> str:
        path = self.engines.settings_file(game, pack)
        if path.is_file() and path.stat().st_size > MAX_SETTINGS:
            raise ValidationError("This pack's settings file is too large to keep in a preset")
        return read_text(path, LATIN1)      # latin-1 keeps every byte, whatever the file's encoding is

    def _write_settings(self, game: Path, pack: str, text: str) -> None:
        path = self.engines.settings_file(game, pack)
        if text:
            write_text(path, text, safe_join(game, BACKUPS), LATIN1)
        else:                               # the game reads a missing file as all defaults
            path.unlink(missing_ok=True)

    def list(self, game: Path) -> list[dict]:
        root = self._root(game)
        rows = []
        for f in root.glob("*.json") if root.is_dir() else []:
            data = _valid(read_json(f)) if ID.match(f.stem) else None
            if data:
                rows.append({"id": f.stem, "name": clean_text(data.get("name"), MAX_NAME) or f.stem, "pack": clean_text(data["pack"], 200),
                             "time": data.get("time") if isinstance(data.get("time"), (int, float)) else 0})
        return sorted(rows, key=lambda r: r["name"].lower())

    def can_restore(self, game: Path) -> str:
        data = _valid(read_json(self._root(game) / PREVIOUS))
        return clean_text(data["pack"], 200) if data and data["pack"] else "off" if data else ""

    def save(self, instance: dict, engine: str, name: str) -> dict:
        """What is active now, under `name`. The same name again replaces that preset."""
        game = self.engines.instances.game_dir(instance["id"])
        pack = self.engines.active(instance, engine)
        if not pack:
            raise ValidationError("Pick a shader pack first: a preset keeps the active pack and its settings")
        name = clean_text(name, MAX_NAME)
        if not name:
            raise ValidationError("Give the preset a name")
        rows = self.list(game)
        same = next((r for r in rows if r["name"].lower() == name.lower()), None)
        if same is None and len(rows) >= MAX_PRESETS:
            raise ValidationError(f"An instance can keep {MAX_PRESETS} presets. Delete one first.")
        preset_id = same["id"] if same else uuid.uuid4().hex[:12]
        root = self._root(game)
        root.mkdir(parents=True, exist_ok=True)
        write_json(root / f"{preset_id}.json", {"name": name, "pack": pack, "settings": self._read_settings(game, pack), "time": time.time()})
        return {"id": preset_id, "name": name, "pack": pack}

    def _load(self, game: Path, preset_id: object) -> dict:
        if not isinstance(preset_id, str) or not ID.match(preset_id):
            raise ValidationError("Bad preset id")
        data = _valid(read_json(self._root(game) / f"{preset_id}.json"))
        if data is None:
            raise NotFoundError("That preset is gone")
        return data

    def _keep_current(self, instance: dict, engine: str, game: Path) -> None:
        pack = self.engines.active(instance, engine)
        root = self._root(game)
        root.mkdir(parents=True, exist_ok=True)
        write_json(root / PREVIOUS, {"pack": pack, "settings": self._read_settings(game, pack) if pack else "", "time": time.time()})

    def apply(self, instance: dict, engine: str, preset_id: str, exists) -> dict:
        game = self.engines.instances.game_dir(instance["id"])
        data = self._load(game, preset_id)
        if not exists(data["pack"]):
            raise NotFoundError(f"{clean_text(data['pack'], 120)} is no longer installed")
        self._keep_current(instance, engine, game)
        self._write_settings(game, data["pack"], data["settings"])
        self.engines.set_active(instance, engine, data["pack"])
        return {"pack": data["pack"]}

    def restore(self, instance: dict, engine: str, exists) -> dict:
        """Back to what was there before the last preset. Works once."""
        game = self.engines.instances.game_dir(instance["id"])
        path = self._root(game) / PREVIOUS
        data = _valid(read_json(path))
        if data is None:
            raise NotFoundError("There is nothing to go back to")
        pack = data["pack"]
        if pack and not exists(pack):
            raise NotFoundError(f"{clean_text(pack, 120)} is no longer installed")
        if pack:
            self._write_settings(game, pack, data["settings"])
        self.engines.set_active(instance, engine, pack)
        path.unlink(missing_ok=True)
        return {"pack": pack}

    def delete(self, instance: dict, preset_id: str) -> None:
        game = self.engines.instances.game_dir(instance["id"])
        self._load(game, preset_id)
        (self._root(game) / f"{preset_id}.json").unlink(missing_ok=True)

    def renamed(self, game: Path, old: str, new: str) -> None:
        """A pack update changed the file's name: presets follow it."""
        for row in self.list(game):
            path = self._root(game) / f"{row['id']}.json"
            data = read_json(path)
            if isinstance(data, dict) and data.get("pack") == old:
                write_json(path, {**data, "pack": new})
