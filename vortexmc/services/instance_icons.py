"""Instance icons: a built-in key, or one picture the player uploaded, kept as icon.png in the instance's own folder.

Built-in keys are Crit Launcher's set drawn with Lucide glyphs, plus VortexMC's own pixel-art blocks (ui/js/components/block_icons.js).
An uploaded picture is a PNG the webview re-encoded through a canvas (so small); what arrives is checked again from its bytes,
stripped of metadata and stored under a fixed name, so nothing a player picks can name a path. The instance's `icon` field is
the key, or "custom" when the picture is used. "" means the default.
"""
from __future__ import annotations

import base64
import os
import secrets
from pathlib import Path
from typing import Any

from ..core.errors import FileSystemError, ValidationError
from ..core.imagecheck import HEAD, parse_head, strip_metadata

CUSTOM = "custom"
FILE = "icon.png"
MAX_BYTES = 128 * 1024
MAX_SIDE = 256
GLYPHS = ("box", "shirt", "cloth", "scroll", "flame", "hammer", "circle", "triangle", "star", "hexagon", "diamond", "heart", "cat", "ghost", "zap", "gem")
BLOCKS = ("workbench", "enchanter", "chest", "furnace", "grass", "dirt", "stone", "ore", "crate", "bookshelf", "lantern", "anvil")
BUILTIN = GLYPHS + BLOCKS


def check_key(key: Any) -> str:
    """The key to store: '' (the default), a built-in key or 'custom'. Anything else is refused."""
    if key in ("", None):
        return ""
    if key in BUILTIN or key == CUSTOM:
        return key
    raise ValidationError("Choose one of the listed icons")


def save(folder: Path, encoded: Any) -> None:
    """Store a PNG (base64, no data: prefix) as the instance's own icon."""
    if not isinstance(encoded, str) or not encoded or len(encoded) > (MAX_BYTES // 3 + 1) * 4:
        raise ValidationError("That icon is too large (128 KB at most)")
    try:
        data = base64.b64decode(encoded, validate=True)
    except ValueError as e:
        raise ValidationError("The icon data is damaged") from e
    found = parse_head(data[:HEAD])
    if len(data) > MAX_BYTES or found is None or found[0] != "png":
        raise ValidationError("An icon must be a small PNG picture")
    if max(found[1], found[2]) > MAX_SIDE:
        raise ValidationError(f"An icon can be up to {MAX_SIDE} pixels on a side")
    clean = strip_metadata(data)
    if clean is None:
        raise ValidationError("That icon file is damaged")
    tmp = folder / f"{FILE}.{secrets.token_hex(4)}.tmp"
    try:
        tmp.write_bytes(clean)
        os.replace(tmp, folder / FILE)
    except OSError as e:
        tmp.unlink(missing_ok=True)
        raise FileSystemError(f"Could not save the icon: {e}") from e


def data_url(folder: Path) -> str:
    """The stored picture as a data: URL the page can show, or '' when there is none."""
    try:
        return "data:image/png;base64," + base64.b64encode((folder / FILE).read_bytes()).decode("ascii")
    except OSError:
        return ""


def remove(folder: Path) -> None:
    (folder / FILE).unlink(missing_ok=True)
