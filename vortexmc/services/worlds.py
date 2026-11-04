"""Worlds of an instance: `minecraft/saves/<folder>/level.dat`. Read-only here; backups live in backups.py.

Everything read from a world (names, versions, icons) is untrusted text, capped before it reaches the UI.
Horizon keeps its saves somewhere else, so its instances have no worlds list.
"""
from __future__ import annotations

import base64
import logging
import os
from pathlib import Path
from typing import Callable

from ..core import nbt
from ..core.errors import ValidationError
from ..core.security import safe_join
from .instances import Instances

log = logging.getLogger(__name__)

MAX_LEVEL_DAT = 4 * 1024 * 1024
MAX_ICON = 64 * 1024
MAX_WORLDS = 500
SIZE_FILE_LIMIT = 60_000        # stop counting after this many files; the size is then shown as "at least"
MODES = {0: "Survival", 1: "Creative", 2: "Adventure", 3: "Spectator"}
PNG = b"\x89PNG\r\n\x1a\n"


def dir_size(path: Path, limit_files: int = SIZE_FILE_LIMIT) -> tuple[int, bool]:
    """(bytes, complete). Links are never followed."""
    total, seen, stack = 0, 0, [path]
    while stack:
        try:
            with os.scandir(stack.pop()) as it:
                for e in it:
                    if e.is_symlink():
                        continue
                    if e.is_dir(follow_symlinks=False):
                        stack.append(Path(e.path))
                    elif e.is_file(follow_symlinks=False):
                        seen += 1
                        if seen > limit_files:
                            return total, False
                        total += e.stat(follow_symlinks=False).st_size
        except OSError:
            continue
    return total, True


def png_data_url(path: Path, limit: int = MAX_ICON) -> str:
    """A small PNG as a data URL, or '' when it is missing, too big, or not a PNG."""
    try:
        if not path.is_file() or path.is_symlink() or path.stat().st_size > limit:
            return ""
        data = path.read_bytes()
    except OSError:
        return ""
    return "data:image/png;base64," + base64.b64encode(data).decode() if data.startswith(PNG) else ""


def _text(value, limit: int = 80) -> str:
    return "".join(c for c in value if c.isprintable())[:limit] if isinstance(value, str) else ""


def read_level(folder: Path) -> dict:
    """What the world list shows, from level.dat. A damaged file gives {'damaged': True}."""
    try:
        file = folder / "level.dat"
        if file.stat().st_size > MAX_LEVEL_DAT:
            raise ValidationError("level.dat is too large")
        _, root = nbt.loads(file.read_bytes())
        data = root.get("Data")
        if not isinstance(data, dict):
            raise ValidationError("level.dat has no world data")
    except (OSError, ValidationError) as e:
        log.info("Unreadable world %s: %s", folder.name, e)
        return {"damaged": True}
    version = data.get("Version")
    mode = data.get("GameType")
    played = data.get("LastPlayed")
    return {"damaged": False, "title": _text(data.get("LevelName")),
            "last_played": int(played) / 1000 if isinstance(played, int) and played > 0 else None,
            "mode": MODES.get(int(mode), "") if isinstance(mode, int) else "",
            "hardcore": bool(data.get("hardcore")),
            "version": _text(version.get("Name"), 32) if isinstance(version, dict) else ""}


class Worlds:
    def __init__(self, instances: Instances, is_active: Callable[[str], bool]):
        self.instances, self.is_active = instances, is_active

    def saves(self, instance_id: str) -> Path:
        if self.instances.get(instance_id).get("type") == "horizon":
            raise ValidationError("Horizon keeps its worlds in its own folder, so VortexMC does not list them here.")
        return self.instances.game_dir(instance_id) / "saves"

    def path(self, instance_id: str, world: object) -> Path:
        """One world's folder, contained in saves/. `world` is a folder name from the list."""
        if not isinstance(world, str) or "/" in world or "\\" in world:
            raise ValidationError("Pick a world from the list")
        folder = safe_join(self.saves(instance_id), world)
        if not (folder / "level.dat").is_file() or folder.is_symlink():
            raise ValidationError("That world is no longer there")
        return folder

    def list(self, instance_id: str) -> list[dict]:
        saves, found = self.saves(instance_id), []
        if not saves.is_dir():
            return found
        for d in sorted(saves.iterdir())[:MAX_WORLDS]:
            try:
                if d.is_symlink() or not d.is_dir() or not (d / "level.dat").is_file():
                    continue
                folder = self.path(instance_id, d.name)
            except (OSError, ValidationError):
                continue
            size, complete = dir_size(folder)
            info = read_level(folder)
            found.append({"folder": d.name, "title": info.get("title") or d.name, "damaged": info["damaged"],
                          "last_played": info.get("last_played"), "mode": info.get("mode", ""),
                          "hardcore": info.get("hardcore", False), "version": info.get("version", ""),
                          "size": size, "size_exact": complete, "icon": png_data_url(folder / "icon.png")})
        found.sort(key=lambda w: -(w["last_played"] or 0))
        return found
