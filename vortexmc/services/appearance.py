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
from typing import Any, Iterable

from ..core.appearance_schema import MAX_RECORDS, PRESET_RULES, THEME_RULES, check_values, clean_name
from ..core.errors import FileSystemError, ValidationError

log = logging.getLogger(__name__)

THEME_FORMAT = "vortexmc-theme"
THEME_VERSION = 2
THEME_SUFFIX = ".vortextheme.json"
PRESET_FORMAT = "vortexmc-preset"
PRESET_VERSION = 1
PRESET_SUFFIX = ".vortexpreset.json"
THEME_REQUIRED = ("theme", "accent")
MAX_FILE_CHARS = 256 * 1024
MAX_BACKGROUND_BYTES = 10 * 1024 * 1024
FILE_KEYS = {"format", "version", "name"}


def build_theme(name: str, ui: dict[str, Any]) -> dict[str, Any]:
    return {"format": THEME_FORMAT, "version": THEME_VERSION, "name": name, **{k: ui[k] for k in THEME_RULES}}


def _write_new(folder: Path, name: str, suffix: str, data: dict[str, Any]) -> Path:
    """Write a new file (never overwrites an earlier export)."""
    slug = re.sub(r"[^a-z0-9]+", "-", name.lower()).strip("-")[:40] or "custom"
    body = json.dumps(data, indent=2)
    try:
        folder.mkdir(parents=True, exist_ok=True)
        for n in range(1, 1000):
            path = folder / (f"{slug}{suffix}" if n == 1 else f"{slug}-{n}{suffix}")
            try:
                with open(path, "x", encoding="utf-8") as f:
                    f.write(body)
                return path
            except FileExistsError:
                continue
    except OSError as e:
        raise FileSystemError(f"Could not save the file: {e}") from e
    raise FileSystemError(f"Too many exported files named {slug}")


def export_theme(folder: Path, name: str, ui: dict[str, Any]) -> Path:
    return _write_new(folder, name, THEME_SUFFIX, build_theme(name, ui))


def export_preset(folder: Path, record: dict[str, Any]) -> Path:
    values = {k: v for k, v in record["values"].items() if k not in ("bg_image", "theme_id")}  # local to this machine
    data = {"format": PRESET_FORMAT, "version": PRESET_VERSION, "name": record["name"], "values": values}
    return _write_new(folder, record["name"], PRESET_SUFFIX, data)


def _read(text: str, fmt: str, newest: int, label: str) -> dict[str, Any]:
    if len(text) > MAX_FILE_CHARS:
        raise ValidationError("That file is too large (256 KB maximum)")
    try:
        raw = json.loads(text)
    except ValueError as e:
        raise ValidationError("That file is not valid JSON") from e
    if not isinstance(raw, dict) or raw.get("format") != fmt:
        raise ValidationError(f"That file is not a VortexMC {label}")
    version = raw.get("version")
    if isinstance(version, bool) or not isinstance(version, int) or version < 1:
        raise ValidationError(f"The {label} has no valid version")
    if version > newest:
        raise ValidationError(f"This {label} was made by a newer VortexMC. Update to use it.")
    return raw


def _file_name(raw: dict[str, Any], fallback: str) -> str:
    try:
        return clean_name(raw["name"])
    except (KeyError, ValueError):
        return fallback


def parse_theme(text: str) -> dict[str, Any]:
    """Validate theme JSON and return a ui config patch. Raises ValidationError. Values only: extra keys are refused."""
    raw = _read(text, THEME_FORMAT, THEME_VERSION, "theme")
    for key in THEME_REQUIRED:
        if key not in raw:
            raise ValidationError(f"The theme is missing “{key}”")
    fields = {k: v for k, v in raw.items() if k not in FILE_KEYS}
    unknown = sorted(str(k) for k in fields if k not in THEME_RULES)
    if unknown:
        raise ValidationError("Theme file: unknown values: " + ", ".join(unknown)[:200])
    patch: dict[str, Any] = {}
    for key, value in fields.items():
        try:
            patch[key] = THEME_RULES[key](value)
        except ValueError as e:
            raise ValidationError(f"Theme value “{key}” {e}") from e
    patch.setdefault("colors", {})  # a theme without colors must not inherit the current ones
    return patch


def theme_name(text: str) -> str:
    return _file_name(json.loads(text), "Imported theme")


def parse_preset(text: str) -> dict[str, Any]:
    """Validate preset JSON and return a record without an id. bg_image and theme_id are local, so a file cannot set them."""
    raw = _read(text, PRESET_FORMAT, PRESET_VERSION, "preset")
    extra = sorted(str(k) for k in raw if k not in FILE_KEYS | {"values"})
    if extra:
        raise ValidationError("Preset file: unknown values: " + ", ".join(extra)[:200])
    rules = {k: v for k, v in PRESET_RULES.items() if k not in ("bg_image", "theme_id")}
    try:
        values = check_values(raw.get("values"), rules)
    except ValueError as e:
        raise ValidationError(f"Preset file: {e}") from e
    return {"name": _file_name(raw, "Imported preset"), "values": values}


def add_record(records: list[dict[str, Any]], record: dict[str, Any], kind: str) -> tuple[list[dict[str, Any]], str]:
    """Append with an id made from the content, so importing the same file twice keeps one copy."""
    digest = hashlib.sha256(json.dumps(record, sort_keys=True).encode("utf-8")).hexdigest()[:12]
    rid = f"u-{digest}"
    if any(r["id"] == rid for r in records):
        return records, rid
    if len(records) >= MAX_RECORDS:
        raise ValidationError(f"You already have {MAX_RECORDS} saved {kind}s. Delete one first.")
    return [*records, {"id": rid, **record}], rid


HOME_FILES = ("skin_file", "cape_file", "flat_file")   # stored next to backgrounds (services/home_media.py)


def backgrounds_in_use(ui: dict[str, Any]) -> set[str]:
    """Pictures a saved preset or theme still points at survive a change of the current background."""
    keys = ("bg_image", *HOME_FILES)
    names = {ui.get(k, "") for k in keys}
    for record in ui.get("presets", []):
        names.update(record["values"].get(k, "") for k in keys)
    for record in ui.get("panoramas", []):
        names.update(record["files"])
        names.add(record["thumb"])
    return names - {""}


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


def remove_backgrounds(folder: Path, keep: Iterable[str] = ()) -> None:
    """Best effort: a locked old file only wastes a little disk."""
    keep = {keep} if isinstance(keep, str) else set(keep)
    if not folder.is_dir():
        return
    for path in folder.iterdir():
        if path.is_file() and path.name not in keep:
            try:
                path.unlink()
            except OSError as e:
                log.warning("Could not remove %s: %s", path.name, e)
