"""A mod's own picture, read from its jar (what Fabric, Quilt, Forge and NeoForge list as the icon / logo file).

The jar is untrusted: only the metadata files and the one named picture are opened, each read is capped, the picture's
first bytes must really be a PNG, JPEG, WebP or GIF, and nothing is extracted to a path taken from the jar. A picture is
kept in the cache folder, keyed by the jar's name, size and time, so a jar is opened once; "no picture" is kept too.
"""
from __future__ import annotations

import hashlib
import json
import re
import tomllib
from pathlib import Path
from typing import Any, Callable

from ..core.errors import ValidationError
from ..core.security import open_jar
from .modmeta import _json, _read

MAX_PICTURE = 1024 ** 2
FILE = re.compile(r"^[^/\\:]{1,190}\.jar(\.disabled)?\Z", re.IGNORECASE)
PICTURE = re.compile(r"^(?!/)(?!.*\.\.)[\w ./+()\-]{1,200}\.(png|jpe?g|webp|gif)\Z", re.IGNORECASE)
KINDS = ((b"\x89PNG\r\n\x1a\n", "image/png", ".png"), (b"\xff\xd8\xff", "image/jpeg", ".jpg"), (b"GIF8", "image/gif", ".gif"))


def _kind(data: bytes) -> tuple[str, str] | None:
    for magic, mime, ext in KINDS:
        if data.startswith(magic):
            return mime, ext
    return (("image/webp", ".webp") if data[:4] == b"RIFF" and data[8:12] == b"WEBP" else None)


def _pick(value: Any) -> str:
    """One path from `"icon.png"` or `{"16": "a.png", "128": "b.png"}` (the largest up to 256 px)."""
    if isinstance(value, dict):
        sized = sorted(((int(k), v) for k, v in value.items() if str(k).isdigit() and isinstance(v, str)), key=lambda kv: kv[0])
        fit = [v for k, v in sized if k <= 256] or [v for _, v in sized]
        return fit[-1] if fit else ""
    return value if isinstance(value, str) else ""


def _named(zf) -> list[str]:
    """Picture paths the jar's metadata names, best first."""
    out: list[str] = []
    fabric = _json(zf, "fabric.mod.json")
    if fabric:
        out.append(_pick(fabric.get("icon")))
    quilt = _json(zf, "quilt.mod.json")
    if quilt:
        meta = (quilt.get("quilt_loader") or {}).get("metadata") or {}
        out.append(_pick(meta.get("icon")))
    for name in ("META-INF/neoforge.mods.toml", "META-INF/mods.toml"):
        data = _read(zf, name)
        if data:
            try:
                mods = tomllib.loads(data.decode("utf-8-sig")).get("mods")
            except (ValueError, UnicodeDecodeError):
                mods = None
            for m in mods if isinstance(mods, list) else []:
                out.append(m.get("logoFile") if isinstance(m, dict) and isinstance(m.get("logoFile"), str) else "")
    old = _read(zf, "mcmod.info")
    if old:
        try:
            info = json.loads(old.decode("utf-8-sig"))
            info = info.get("modList") if isinstance(info, dict) else info
            out += [m.get("logoFile", "") for m in info if isinstance(m, dict)] if isinstance(info, list) else []
        except (ValueError, UnicodeDecodeError):
            pass
    return [p for p in out if isinstance(p, str) and p] + ["pack.png"]


def jar_icon(jar: Path) -> tuple[bytes, str, str] | None:
    """(bytes, mime, extension) of the jar's own picture, or None."""
    try:
        zf = open_jar(jar)
    except (ValidationError, OSError):
        return None
    with zf:
        for name in _named(zf):
            if not PICTURE.match(name):
                continue
            data = _read(zf, name, MAX_PICTURE)
            kind = _kind(data) if data else None
            if kind:
                return data, kind[0], kind[1]
    return None


class ModIcons:
    def __init__(self, folder: Path, game_dir: Callable[[str], Path]):
        self.folder, self.game_dir = Path(folder), game_dir

    def served(self, instance_id: str, name: str) -> tuple[Path, str] | None:
        """For the UI server: the picture of `mods/<name>` in an instance, or None."""
        if not FILE.match(name or ""):
            return None
        try:
            jar = self.game_dir(instance_id) / "mods" / name
            st = jar.stat()
        except Exception:
            return None
        if not jar.is_file():
            return None
        stem = hashlib.sha256(f"{instance_id}|{name}|{st.st_size}|{st.st_mtime_ns}".encode()).hexdigest()[:32]
        for ext, mime in ((".png", "image/png"), (".jpg", "image/jpeg"), (".webp", "image/webp"), (".gif", "image/gif")):
            if (self.folder / f"{stem}{ext}").is_file():
                return self.folder / f"{stem}{ext}", mime
        if (self.folder / f"{stem}.none").is_file():
            return None
        found = jar_icon(jar)
        self.folder.mkdir(parents=True, exist_ok=True)
        if found is None:
            (self.folder / f"{stem}.none").write_bytes(b"")
            return None
        data, mime, ext = found
        path = self.folder / f"{stem}{ext}"
        tmp = path.with_suffix(ext + ".part")
        tmp.write_bytes(data)
        tmp.replace(path)
        return path, mime
