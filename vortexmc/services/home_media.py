"""Files behind the Home hero: the custom skin, cape and flat picture, plus the stats tiles.

The webview decodes a picked file and re-encodes it through a canvas; what arrives here is checked again from its bytes,
stripped of metadata and stored under a generated name in the media folder (the same folder and name shape as backgrounds,
so the local server needs no new route). Nothing here decodes pixels. Remote URLs are never accepted: only bytes.
"""
from __future__ import annotations

import base64
import binascii
import hashlib
import os
import secrets
from pathlib import Path
from typing import Any

from ..core.errors import FileSystemError, ValidationError
from ..core.imagecheck import HEAD, parse_head, strip_metadata

MAX_SKIN_BYTES = 1024 ** 2
MAX_FLAT_SIDE = 2048
SKIN_SIZES = {(64, 64), (64, 32)}
FILE_KINDS = {"skin": "skin_file", "cape": "cape_file", "flat": "flat_file"}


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


def home_stats(instances: list[dict[str, Any]], mods_of) -> dict[str, int]:
    """Totals over every instance. mods_of(instance) counts its installed content; a failure there counts as none."""
    def count(i: dict[str, Any]) -> int:
        try:
            return int(mods_of(i))
        except (OSError, ValueError, KeyError, TypeError):
            return 0
    return {"playtime_s": sum(int(i.get("playtime_s") or 0) for i in instances), "instances": len(instances),
            "launches": sum(int(i.get("sessions") or 0) for i in instances), "mods": sum(count(i) for i in instances)}
