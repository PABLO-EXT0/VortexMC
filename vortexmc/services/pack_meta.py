"""What a resource or shader pack says about itself, read without unpacking it, and the checks a new pack must pass.

Packs come from anywhere, so everything here is untrusted: text is flattened to plain text and stripped of control and
direction characters before it leaves this file, sizes are capped, and nothing inside a pack is ever run or extracted.
"""
from __future__ import annotations

import json
import re
import zipfile
from dataclasses import dataclass
from pathlib import Path

from ..core.errors import ValidationError, VortexError
from ..core.security import check_zip, is_executable_name, open_jar, read_member

MAX_MCMETA = 256 * 1024
MAX_ICON = 512 * 1024
MAX_DESCRIPTION = 300
MAX_DEPTH = 8
MANIFEST, ICON, SHADERS = "pack.mcmeta", "pack.png", "shaders/"
HORIZON_MANIFEST = "horizon-shaders.toml"
_CONTROL = re.compile(r"[\x00-\x08\x0b-\x1f\x7f-\x9f\u200e\u200f\u202a-\u202e\u2066-\u2069]")
_FORMAT_CODE = re.compile(r"§.?", re.S)
BIG = 2 ** 31


def clean_text(value: object, limit: int = MAX_DESCRIPTION) -> str:
    """Plain text only: no § codes, no control or bidi characters. The UI puts it in text nodes on top of this."""
    if not isinstance(value, str):
        return ""
    text = _CONTROL.sub("", _FORMAT_CODE.sub("", value))
    return " ".join(text.split())[:limit]


def _flatten(value: object, depth: int = 0) -> str:
    """A text component (string, list or object) as the words it shows."""
    if depth > MAX_DEPTH:
        return ""
    if isinstance(value, str):
        return value
    if isinstance(value, (int, float)) and not isinstance(value, bool):
        return str(value)
    if isinstance(value, list):
        return "".join(_flatten(v, depth + 1) for v in value[:64])
    if isinstance(value, dict):
        head = value.get("text") if isinstance(value.get("text"), str) else value.get("fallback") or value.get("translate") or ""
        return _flatten(head, depth + 1) + _flatten(value.get("extra", []), depth + 1)
    return ""


def _number(value: object) -> int | None:
    if isinstance(value, bool):
        return None
    if isinstance(value, int):
        return value if 0 <= value < BIG else None
    if isinstance(value, float) and 0 <= value < BIG:
        return int(value)       # the game reads a decimal as its whole part
    return None


def _format(value: object, default_minor: int) -> tuple[int, int] | None:
    """`pack.mcmeta`'s newer form: a number, or [major, minor]."""
    if isinstance(value, list) and 1 <= len(value) <= 256:
        parts = [_number(v) for v in value[:2]]
        if parts[0] is None or (len(parts) > 1 and parts[1] is None):
            return None
        return parts[0], parts[1] if len(parts) > 1 else default_minor
    number = _number(value)
    return None if number is None else (number, default_minor)


def _range(value: object) -> tuple[int, int] | None:
    """`supported_formats`: a number, [min, max] or {min_inclusive, max_inclusive}."""
    if isinstance(value, dict):
        value = [value.get("min_inclusive"), value.get("max_inclusive")]
    if isinstance(value, list) and len(value) == 2:
        low, high = _number(value[0]), _number(value[1])
        return (low, high) if low is not None and high is not None and low <= high else None
    number = _number(value)
    return None if number is None else (number, number)


@dataclass(frozen=True)
class Declared:
    """The three generations of format fields. A game reads only the ones its version knows."""
    pack_format: int | None = None
    supported: tuple[int, int] | None = None
    low: tuple[int, int] | None = None
    high: tuple[int, int] | None = None

    def span(self, major: int, first_minor: int, first_range: int) -> tuple[tuple[int, int], tuple[int, int]] | None:
        """(lowest, highest) formats the pack claims, for a game reading format `major`."""
        if major >= first_minor and self.low is not None and self.high is not None:
            return self.low, self.high
        if major >= first_range and self.supported is not None:
            return (self.supported[0], 0), (self.supported[1], BIG)
        if self.pack_format is not None:
            return (self.pack_format, 0), (self.pack_format, BIG)
        return None

    def text(self) -> str:
        if self.low is not None and self.high is not None:
            return str(self.low[0]) if self.low[0] == self.high[0] else f"{self.low[0]}-{self.high[0]}"
        if self.supported is not None and self.supported[0] != self.supported[1]:
            return f"{self.supported[0]}-{self.supported[1]}"
        return "" if self.pack_format is None else str(self.pack_format)


def read_mcmeta(raw: bytes) -> tuple[str, Declared]:
    """(description, declared formats). Raises ValidationError when it is not a pack manifest."""
    try:
        data = json.loads(raw.decode("utf-8-sig", "replace"))
    except (ValueError, RecursionError) as e:
        raise ValidationError("pack.mcmeta is not valid JSON") from e
    pack = data.get("pack") if isinstance(data, dict) else None
    if not isinstance(pack, dict):
        raise ValidationError("pack.mcmeta has no pack section")
    declared = Declared(_number(pack.get("pack_format")), _range(pack.get("supported_formats")),
                        _format(pack.get("min_format"), 0), _format(pack.get("max_format"), BIG))
    if declared.pack_format is None and declared.supported is None and (declared.low is None or declared.high is None):
        raise ValidationError("pack.mcmeta does not say which game versions it is for")
    return clean_text(_flatten(pack.get("description", ""))), declared


@dataclass
class Facts:
    description: str = ""
    declared: Declared | None = None
    has_icon: bool = False
    has_shaders: bool = False
    problem: str = ""


def _shader_root(names: set[str]) -> bool:
    return any(n.startswith(SHADERS) for n in names)


def _shader_nested(names: set[str]) -> bool:
    return any(n.split("/")[1:2] == ["shaders"] for n in names)


def _open(path: Path) -> zipfile.ZipFile:
    """open_jar's table-of-contents check, with words that fit a pack."""
    try:
        return open_jar(path)
    except ValidationError as e:
        raise ValidationError("That file is not a readable zip, or it is over 1 GiB") from e


def read_zip(path: Path) -> Facts:
    """A zip pack's facts. A bad file is listed with why, never hidden."""
    facts = Facts()
    try:
        with _open(path) as zf:
            names = set(zf.namelist())
            facts.has_icon = ICON in names
            facts.has_shaders = _shader_root(names) or _shader_nested(names)
            if MANIFEST in names:
                try:
                    facts.description, facts.declared = read_mcmeta(read_member(zf, MANIFEST, MAX_MCMETA))
                except ValidationError as e:
                    facts.problem = e.message
            elif not facts.has_shaders:
                facts.problem = "No pack.mcmeta at the top of the zip"
    except (VortexError, OSError, ValueError, zipfile.BadZipFile) as e:
        facts.problem = getattr(e, "message", "") or "This zip could not be read"
    return facts


def read_folder(path: Path) -> Facts:
    facts = Facts(has_icon=(path / ICON).is_file(), has_shaders=(path / "shaders").is_dir())
    manifest = path / MANIFEST
    try:
        if manifest.is_file() and not manifest.is_symlink():
            if manifest.stat().st_size > MAX_MCMETA:
                raise ValidationError("pack.mcmeta is too large")
            facts.description, facts.declared = read_mcmeta(manifest.read_bytes())
        elif not facts.has_shaders:
            facts.problem = "No pack.mcmeta in this folder"
    except ValidationError as e:
        facts.problem = e.message
    except OSError:
        facts.problem = "This folder could not be read"
    return facts


def read_icon(path: Path) -> bytes | None:
    """The pack's pack.png bytes, unchecked and capped. The caller checks that they really are a picture."""
    try:
        if path.is_dir():
            icon = path / ICON
            return icon.read_bytes() if icon.is_file() and not icon.is_symlink() and icon.stat().st_size <= MAX_ICON else None
        with _open(path) as zf:
            info = zf.getinfo(ICON)
            return read_member(zf, ICON, MAX_ICON) if info.file_size <= MAX_ICON else None
    except (VortexError, OSError, KeyError, ValueError, zipfile.BadZipFile):
        return None


def check_pack_zip(path: Path, kind: str) -> Facts:
    """A new resource or shader pack, before it is copied anywhere. Caps and path rules come from check_zip; nothing is extracted.
    `kind` is resourcepack or shader. A program inside refuses the whole file: packs are only data."""
    try:
        with _open(path) as zf:
            check_zip(zf)
            names = {i.filename for i in zf.infolist()}
    except zipfile.BadZipFile as e:
        raise ValidationError("That file is not a readable zip, or it is over 1 GiB") from e
    risky = next((n for n in sorted(names) if is_executable_name(n) or n.lower().endswith(".jar")), None)
    if risky:
        raise ValidationError(f"This pack holds a program ({Path(risky).name}), so it was not installed. Packs are only data.")
    if kind == "resourcepack":
        if MANIFEST not in names:
            nested = any(n.split("/")[1:] == [MANIFEST] for n in names)
            raise ValidationError("pack.mcmeta is one folder too deep: the zip must have it at the top" if nested
                                  else "This is not a resource pack: it has no pack.mcmeta")
    elif not (_shader_root(names) or _shader_nested(names)):
        raise ValidationError("This is not a shader pack: it has no shaders folder")
    facts = read_zip(path)
    if facts.problem:
        raise ValidationError(facts.problem)
    return facts
