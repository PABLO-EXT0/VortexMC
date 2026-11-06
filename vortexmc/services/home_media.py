"""Files behind the Home hero: the panorama library and the custom skin, cape and flat picture, plus the stats tiles.

The webview decodes a picked file and re-encodes it through a canvas; what arrives here is checked again from its bytes,
stripped of metadata and stored under a generated name in the media folder (the same folder and name shape as backgrounds,
so the local server needs no new route). Nothing here decodes pixels. Remote URLs are never accepted: only bytes.
"""
from __future__ import annotations

import base64
import binascii
import hashlib
import os
import re
import secrets
import struct
import zipfile
from pathlib import Path
from typing import Any

from ..core.appearance_schema import MAX_PANORAMAS, clean_name
from ..core.errors import FileSystemError, ValidationError
from ..core.imagecheck import HEAD, parse_head, strip_metadata

MAX_SKIN_BYTES = 1024 ** 2
MAX_PANO_BYTES = 12 * 1024 ** 2
MAX_THUMB_BYTES = 256 * 1024
MAX_PANO_SIDE = 8192
MAX_FACE_SIDE = 2048
MAX_THUMB_SIDE = 640
MAX_FLAT_SIDE = 2048
SKIN_SIZES = {(64, 64), (64, 32)}
FILE_KINDS = {"skin": "skin_file", "cape": "cape_file", "flat": "flat_file"}
GAME_FACES = tuple(f"assets/minecraft/textures/gui/title/background/panorama_{i}.png" for i in range(6))
_VERSION_FILE = re.compile(r"^[A-Za-z0-9][A-Za-z0-9._ -]{0,63}\Z")


def _decode(encoded: Any, limit: int, label: str) -> bytes:
    if not isinstance(encoded, str) or not encoded:
        raise ValidationError(f"No {label} data received")
    if len(encoded) > (limit // 3 + 1) * 4:
        raise ValidationError(f"That {label} is too large")
    try:
        return base64.b64decode(encoded, validate=True)
    except (binascii.Error, ValueError) as e:
        raise ValidationError(f"The {label} data is damaged") from e


def _facts(data: bytes, label: str, kinds: tuple[str, ...]) -> tuple[str, int, int]:
    found = parse_head(data[:HEAD])
    if found is None or found[0] not in kinds:
        raise ValidationError(f"That {label} is not a {' or '.join(k.upper() for k in kinds)} image")
    return found


def _store(folder: Path, data: bytes, kind: str) -> str:
    clean = strip_metadata(data)
    if clean is None:
        raise ValidationError("That image file is damaged")
    name = f"{hashlib.sha256(clean).hexdigest()[:16]}.{'png' if kind == 'png' else 'jpg'}"
    tmp = folder / f"{name}.{secrets.token_hex(4)}.tmp"
    try:
        folder.mkdir(parents=True, exist_ok=True)
        tmp.write_bytes(clean)
        os.replace(tmp, folder / name)
    except OSError as e:
        tmp.unlink(missing_ok=True)
        raise FileSystemError(f"Could not save the image: {e}") from e
    return name


def save_skin_file(folder: Path, kind: str, encoded: Any) -> str:
    """kind: skin (64x64 or 64x32), cape (64x32) or flat (any PNG cutout up to 2048 px)."""
    if kind not in FILE_KINDS:
        raise ValidationError("Unknown skin file kind")
    data = _decode(encoded, MAX_SKIN_BYTES, "picture")
    if len(data) > MAX_SKIN_BYTES:
        raise ValidationError("That picture is too large (1 MB maximum)")
    _, width, height = _facts(data, "picture", ("png",))
    if kind == "skin" and (width, height) not in SKIN_SIZES:
        raise ValidationError(f"A skin must be 64x64 or 64x32 pixels; this one is {width}x{height}")
    if kind == "cape" and (width, height) != (64, 32):
        raise ValidationError(f"A cape must be 64x32 pixels; this one is {width}x{height}")
    if kind == "flat" and max(width, height) > MAX_FLAT_SIDE:
        raise ValidationError(f"A flat picture can be up to {MAX_FLAT_SIDE} pixels on its longest side")
    return _store(folder, data, "png")


def _save_picture(folder: Path, encoded: Any, side: int, limit: int) -> str:
    data = _decode(encoded, limit, "image")
    kind, width, height = _facts(data, "image", ("png", "jpeg"))
    if max(width, height) > side:
        raise ValidationError(f"That image is too large ({side} pixels maximum)")
    return _store(folder, data, kind)


def add_panorama(folder: Path, records: list[dict[str, Any]], *, name: Any, kind: Any, files: Any, thumb: Any) -> dict[str, Any]:
    """Stores one library entry and returns its record. kind: image, equirect or cube (six square faces, 0..5)."""
    if len(records) >= MAX_PANORAMAS:
        raise ValidationError(f"The library holds {MAX_PANORAMAS} panoramas. Remove one first.")
    if kind not in ("image", "equirect", "cube"):
        raise ValidationError("Unknown panorama kind")
    if not isinstance(files, list) or len(files) != (6 if kind == "cube" else 1):
        raise ValidationError("A six-face panorama needs six pictures; the others need one")
    try:
        clean = clean_name(name)
    except ValueError as e:
        raise ValidationError("Give the panorama a plain name of up to 60 characters") from e
    side = MAX_FACE_SIDE if kind == "cube" else MAX_PANO_SIDE
    stored = [_save_picture(folder, f, side, MAX_PANO_BYTES) for f in files]
    return {"id": f"p{secrets.token_hex(6)}", "name": clean, "kind": kind, "files": stored,
            "thumb": _save_picture(folder, thumb, MAX_THUMB_SIDE, MAX_THUMB_BYTES)}


def installed_versions(versions_dir: Path) -> list[str]:
    """Game versions with a client jar on disk, for the opt-in title panorama. Newest folder first."""
    try:
        found = [p for p in versions_dir.iterdir() if p.is_dir() and _VERSION_FILE.match(p.name) and (p / f"{p.name}.jar").is_file()]
    except OSError:
        return []
    return [p.name for p in sorted(found, key=lambda p: p.stat().st_mtime, reverse=True)]


def read_game_panorama(jar: Path) -> list[str] | None:
    """The six title-screen faces of an installed game, as base64 PNG, read straight from its jar for this one view. They are
    never written anywhere. None when this version has no such files."""
    faces = []
    try:
        with zipfile.ZipFile(jar) as zf:
            for name in GAME_FACES:
                info = zf.getinfo(name)
                if info.file_size > MAX_PANO_BYTES:
                    return None
                data = zf.read(info)
                found = parse_head(data[:HEAD])
                if found is None or found[0] != "png" or max(found[1], found[2]) > MAX_FACE_SIDE:
                    return None
                faces.append(base64.b64encode(data).decode("ascii"))
    except (OSError, KeyError, zipfile.BadZipFile, struct.error):
        return None
    return faces


def home_stats(instances: list[dict[str, Any]], mods_of) -> dict[str, int]:
    """Totals over every instance. mods_of(instance) counts its installed content; a failure there counts as none."""
    def count(i: dict[str, Any]) -> int:
        try:
            return int(mods_of(i))
        except (OSError, ValueError, KeyError, TypeError):
            return 0
    return {"playtime_s": sum(int(i.get("playtime_s") or 0) for i in instances), "instances": len(instances),
            "launches": sum(int(i.get("sessions") or 0) for i in instances), "mods": sum(count(i) for i in instances)}
