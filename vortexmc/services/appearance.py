"""Theme files and background images. No UI or bridge knowledge."""
from __future__ import annotations

import base64
import binascii
import hashlib
import json
import logging
import os
import re
from pathlib import Path
from typing import Any

from ..core.config import SCHEMA
from ..core.errors import FileSystemError, ValidationError

log = logging.getLogger(__name__)

THEME_FORMAT = "vortexmc-theme"
THEME_VERSION = 1
THEME_REQUIRED = ("theme", "accent")
THEME_OPTIONAL = ("colors", "density", "radius", "font", "glass_intensity")
MAX_THEME_CHARS = 64 * 1024
MAX_BACKGROUND_BYTES = 10 * 1024 * 1024


def build_theme(name: str, ui: dict[str, Any]) -> dict[str, Any]:
    fields = {k: ui[k] for k in THEME_REQUIRED + THEME_OPTIONAL}
    return {"format": THEME_FORMAT, "version": THEME_VERSION, "name": name, **fields}


def export_theme(folder: Path, name: str, ui: dict[str, Any]) -> Path:
    """Write a new file (never overwrites an earlier export)."""
    slug = re.sub(r"[^a-z0-9]+", "-", name.lower()).strip("-")[:40] or "custom"
    body = json.dumps(build_theme(name, ui), indent=2)
    try:
        folder.mkdir(parents=True, exist_ok=True)
        for n in range(1, 1000):
            path = folder / (f"theme-{slug}.json" if n == 1 else f"theme-{slug}-{n}.json")
            try:
                with open(path, "x", encoding="utf-8") as f:
                    f.write(body)
                return path
            except FileExistsError:
                continue
    except OSError as e:
        raise FileSystemError(f"Could not save the theme: {e}") from e
    raise FileSystemError(f"Too many exported themes named {slug}")


def parse_theme(text: str) -> dict[str, Any]:
    """Validate theme JSON and return a ui config patch. Raises ValidationError."""
    if len(text) > MAX_THEME_CHARS:
        raise ValidationError("That file is too large to be a theme")
    try:
        raw = json.loads(text)
    except ValueError as e:
        raise ValidationError("That file is not valid JSON") from e
    if not isinstance(raw, dict) or raw.get("format") != THEME_FORMAT:
        raise ValidationError("That file is not a VortexMC theme")
    version = raw.get("version")
    if isinstance(version, bool) or not isinstance(version, int) or version < 1:
        raise ValidationError("The theme has no valid version")
    if version > THEME_VERSION:
        raise ValidationError("This theme was made by a newer VortexMC. Update to use it.")
    patch: dict[str, Any] = {}
    for key in THEME_REQUIRED + THEME_OPTIONAL:
        if key not in raw:
            if key in THEME_REQUIRED:
                raise ValidationError(f"The theme is missing “{key}”")
            continue
        try:
            patch[key] = SCHEMA["ui"][key](raw[key])
        except ValueError as e:
            raise ValidationError(f"Theme value “{key}” {e}") from e
    patch.setdefault("colors", {})  # a theme without colors must not inherit the current ones
    return patch


def image_extension(data: bytes) -> str | None:
    """Identify by content, never by the file name. SVG is excluded on purpose (it can script)."""
    if data.startswith(b"\x89PNG\r\n\x1a\n"):
        return "png"
    if data.startswith(b"\xff\xd8\xff"):
        return "jpg"
    if data[:6] in (b"GIF87a", b"GIF89a"):
        return "gif"
    if data[:4] == b"RIFF" and data[8:12] == b"WEBP":
        return "webp"
    return None


def save_background(folder: Path, encoded: Any) -> str:
    """Decode, verify and store an image. Returns its generated file name."""
    if not isinstance(encoded, str) or not encoded:
        raise ValidationError("No image data received")
    if len(encoded) > (MAX_BACKGROUND_BYTES // 3 + 1) * 4:
        raise ValidationError("That image is too large (10 MB maximum)")
    try:
        data = base64.b64decode(encoded, validate=True)
    except (binascii.Error, ValueError) as e:
        raise ValidationError("The image data is damaged") from e
    ext = image_extension(data)
    if ext is None:
        raise ValidationError("Use a PNG, JPEG, WebP or GIF image")
    name = f"{hashlib.sha256(data).hexdigest()[:16]}.{ext}"
    tmp = folder / (name + ".tmp")
    try:
        folder.mkdir(parents=True, exist_ok=True)
        tmp.write_bytes(data)
        os.replace(tmp, folder / name)
    except OSError as e:
        tmp.unlink(missing_ok=True)
        raise FileSystemError(f"Could not save the image: {e}") from e
    return name


def remove_backgrounds(folder: Path, keep: str = "") -> None:
    """Best effort: a locked old file only wastes a little disk."""
    if not folder.is_dir():
        return
    for path in folder.iterdir():
        if path.is_file() and path.name != keep:
            try:
                path.unlink()
            except OSError as e:
                log.warning("Could not remove %s: %s", path.name, e)
