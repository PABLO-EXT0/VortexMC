"""What a world transfer needs to know about one world and one target, read without trusting anything.

level.dat goes through core/nbt (size, depth and length caps). The target's Minecraft data version comes from the client
jar's own `version.json` (`world_version`), read with the same jar guards as pack formats; without the jar we compare
release names, and anything else (snapshots, odd ids) is "unknown", never a guess. Folder names that land on disk are
cleaned here for every OS: characters Windows cannot store, reserved device names, trailing dots and spaces, length.
"""
from __future__ import annotations

import json
import os
import re
import sys
import zipfile
from pathlib import Path
from typing import Callable

from ..core import nbt
from ..core.errors import ValidationError, VortexError
from ..core.security import MAX_JAR_BYTES, open_jar, read_member
from .pack_formats import version_key

MAX_LEVEL_DAT = 4 * 1024 * 1024
MAX_VERSION_JSON = 64 * 1024
MAX_FOLDER = 80                 # characters; deep saves paths still fit Windows' 260 with room for region files
FALLBACK_NAME = "World"
_BAD = set('<>:"/\\|?*') | {chr(i) for i in range(32)} | {"\x7f"}
_RESERVED = {"con", "prn", "aux", "nul", *(f"com{i}" for i in range(10)), *(f"lpt{i}" for i in range(10)),
             "conin$", "conout$"}
MODDED_KEYS = ("FML", "fml", "forge", "Forge", "fabric", "quilt")
LEVELS = ("red", "amber", "blue")


def _text(value, limit: int = 80) -> str:
    return "".join(c for c in value if c.isprintable())[:limit] if isinstance(value, str) else ""


def _int(value) -> int | None:
    return int(value) if isinstance(value, int) and not isinstance(value, bool) and 0 < value < 1 << 31 else None


def level_facts(folder: Path) -> dict:
    """Name, data version, version name, last played and whether it was ever modded. A damaged file: damaged True."""
    out = {"damaged": True, "name": "", "data_version": None, "version": "", "last_played": None, "modded": False}
    try:
        file = folder / "level.dat"
        if file.is_symlink() or file.stat().st_size > MAX_LEVEL_DAT:
            return out
        _, root = nbt.loads(file.read_bytes())
    except (OSError, ValidationError):
        return out
    data = root.get("Data")
    if not isinstance(data, dict):
        return out
    version = data.get("Version") if isinstance(data.get("Version"), dict) else {}
    played = data.get("LastPlayed")
    modded = bool(data.get("WasModded")) or any(k in root or k in data for k in MODDED_KEYS)
    return {"damaged": False, "name": _text(data.get("LevelName")),
            "data_version": _int(data.get("DataVersion")) or _int(version.get("Id")),
            "version": _text(version.get("Name"), 32),
            "last_played": int(played) / 1000 if isinstance(played, int) and played > 0 else None, "modded": modded}


def world_version_in_jar(jar: Path) -> int | None:
    """`world_version` from a client jar's version.json (Mojang's data version for that exact game), or None."""
    try:
        if jar.stat().st_size > MAX_JAR_BYTES:
            return None
        with open_jar(jar) as zf:
            data = json.loads(read_member(zf, "version.json", MAX_VERSION_JSON))
    except (VortexError, OSError, ValueError, zipfile.BadZipFile):
        return None
    return _int(data.get("world_version")) if isinstance(data, dict) else None


class DataVersions:
    """Data version per Minecraft version, from the installed client jar, cached by the jar's size and time."""

    def __init__(self, jar_of: Callable[[str], Path]):
        self.jar_of, self._seen = jar_of, {}

    def of(self, mc: str) -> int | None:
        try:
            jar = self.jar_of(mc)
            st = jar.stat()
        except (OSError, VortexError, ValueError):
            return None
        key = (str(jar), st.st_size, st.st_mtime_ns)
        if key not in self._seen:
            self._seen[key] = world_version_in_jar(jar)
        return self._seen[key]


def compare(world: dict, target_mc: str, target_dv: int | None) -> str:
    """newer | older | same | unknown: the world against the target game."""
    wdv = world.get("data_version")
    if wdv and target_dv:
        return "newer" if wdv > target_dv else "older" if wdv < target_dv else "same"
    a, b = version_key(world.get("version") or ""), version_key(target_mc or "")
    if a is None or b is None:
        return "unknown"
    return "newer" if a > b else "older" if a < b else "same"


def flags(world: dict, target: dict, target_dv: int | None, source_loader: str) -> list[dict]:
    """Red: newer than the target (it may not open, or break). Amber: older (opening upgrades it for good).
    Blue: modded (its mods are needed too) and "unknown" (we cannot tell the version)."""
    out = []
    order = compare(world, str(target.get("mc_version") or ""), target_dv)
    if order == "newer":
        out.append({"level": "red", "code": "newer"})
    elif order == "older":
        out.append({"level": "amber", "code": "older"})
    elif order == "unknown":
        out.append({"level": "blue", "code": "unknown"})
    if world.get("modded") or source_loader:
        same = bool(source_loader) and source_loader == (target.get("loader") or "")
        out.append({"level": "blue", "code": "modded_same" if same else "modded", "loader": source_loader})
    return out


def worst(found: list[dict]) -> str:
    levels = {f["level"] for f in found}
    return next((lv for lv in LEVELS if lv in levels), "")


# --- names on disk ---
def sanitize_folder(name: object) -> str:
    """A folder name every OS can hold, close to what the person sees."""
    text = "".join("_" if c in _BAD else c for c in name) if isinstance(name, str) else ""
    text = re.sub(r"\s+", " ", text).strip().lstrip(".")[:MAX_FOLDER].rstrip(" .")   # no hidden or dot-dot names
    if text in ("", ".", "..") or set(text) <= {"_", " ", "."}:
        return FALLBACK_NAME
    if text.split(".")[0].strip().lower() in _RESERVED:
        text = f"{text}_"
    return text


def free_folder(saves: Path, name: str) -> str:
    """`name`, or `name (2)`, `name (3)`... when taken (case-insensitive, for Windows and macOS)."""
    base = sanitize_folder(name)
    try:
        taken = {p.name.lower() for p in saves.iterdir()} if saves.is_dir() else set()
    except OSError:
        taken = set()
    if base.lower() not in taken:
        return base
    for n in range(2, 1000):
        candidate = f"{base[:MAX_FOLDER - 6]} ({n})"
        if candidate.lower() not in taken:
            return candidate
    raise ValidationError("Too many worlds with that name already exist")


def name_taken(saves: Path, name: str) -> bool:
    try:
        return saves.is_dir() and any(p.name.lower() == name.lower() for p in saves.iterdir())
    except OSError:
        return False


# --- the game holding a world open ---
def session_locked(folder: Path) -> bool:
    """True when another program (the game) holds session.lock. Missing or unreadable means "not known to be open"."""
    lock = folder / "session.lock"
    try:
        if not lock.is_file() or lock.is_symlink():
            return False
        fd = os.open(lock, os.O_RDWR)
    except PermissionError:
        return sys.platform == "win32"     # Windows refuses to open a file the game has locked
    except OSError:
        return False
    try:
        if sys.platform == "win32":
            import msvcrt
            try:
                msvcrt.locking(fd, msvcrt.LK_NBLCK, 1)
            except OSError:
                return True
            os.lseek(fd, 0, os.SEEK_SET)
            msvcrt.locking(fd, msvcrt.LK_UNLCK, 1)
            return False
        import fcntl
        try:
            fcntl.lockf(fd, fcntl.LOCK_EX | fcntl.LOCK_NB)
        except OSError:
            return True
        fcntl.lockf(fd, fcntl.LOCK_UN)
        return False
    finally:
        os.close(fd)
