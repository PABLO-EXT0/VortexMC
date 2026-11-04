"""Read what a mod jar says about itself (Fabric, Quilt, Forge, NeoForge) without extracting anything.

A jar is untrusted: only a few fixed members are opened, each read is size-capped (header sizes can lie, so
the cap is on the bytes actually read), and every string that comes out is length-limited and shape-checked.

meta shape: {loader, id, ids (everything it provides), version, name, depends [id], breaks [id], client_only}
read_mod -> {"variants": {loader: meta}, "error": str | None}; a jar may carry several loaders' metadata.
"""
from __future__ import annotations

import io
import json
import re
import tomllib
import zipfile
from pathlib import Path
from typing import Any

MAX_META = 1 << 20          # 1 MiB per metadata file
MAX_NESTED = 8 << 20        # nested jars (Fabric jar-in-jar) are read only for their own id
MAX_NESTED_COUNT = 100
ID = re.compile(r"^[A-Za-z0-9_.\-]{1,100}$")
# Provided by the game or the loader, never a separate mod file.
PLATFORM = {"minecraft", "java", "fabricloader", "fabric-loader", "quilt_loader", "quilt-loader", "forge", "neoforge",
            "fml", "javafml", "lowcodefml"}


def _text(value: Any, limit: int = 120) -> str:
    return value.strip()[:limit] if isinstance(value, str) else ""


def _id(value: Any) -> str | None:
    return value if isinstance(value, str) and ID.match(value) else None


def _ids(items: Any) -> list[str]:
    """Ids from a list of strings or {id: ...} objects, or the keys of a dict."""
    if isinstance(items, dict):
        items = list(items)
    out = []
    for it in items if isinstance(items, list) else []:
        found = _id(it.get("id") if isinstance(it, dict) else it)
        if found:
            out.append(found)
    return out[:200]


def _read(zf: zipfile.ZipFile, name: str, limit: int = MAX_META) -> bytes | None:
    try:
        with zf.open(name) as f:
            data = f.read(limit + 1)
    except (KeyError, RuntimeError, zipfile.BadZipFile, NotImplementedError, OSError):
        return None
    return None if len(data) > limit else data


def _json(zf: zipfile.ZipFile, name: str) -> dict | None:
    data = _read(zf, name)
    if data is None:
        return None
    try:
        value = json.loads(data.decode("utf-8-sig"))
    except (ValueError, UnicodeDecodeError):
        return None
    return value if isinstance(value, dict) else None


def _fabric(zf: zipfile.ZipFile) -> dict | None:
    d = _json(zf, "fabric.mod.json")
    mid = _id(d.get("id")) if d else None
    if not mid:
        return None
    ids = [mid, *_ids(d.get("provides"))]
    for nested in _nested_ids(zf):
        if nested not in ids:
            ids.append(nested)
    env = d.get("environment")
    return {"loader": "fabric", "id": mid, "ids": ids, "version": _text(d.get("version"), 60), "name": _text(d.get("name")),
            "depends": _ids(d.get("depends")), "breaks": _ids(d.get("breaks")) + _ids(d.get("conflicts")),
            "client_only": env == "client"}


def _nested_ids(zf: zipfile.ZipFile) -> list[str]:
    """Ids of jars bundled inside (Fabric API ships its modules this way)."""
    out = []
    names = [n for n in zf.namelist() if n.startswith("META-INF/jars/") and n.endswith(".jar")][:MAX_NESTED_COUNT]
    for name in names:
        data = _read(zf, name, MAX_NESTED)
        if data is None:
            continue
        try:
            with zipfile.ZipFile(io.BytesIO(data)) as inner:
                d = _json(inner, "fabric.mod.json") or _json(inner, "quilt.mod.json")
        except zipfile.BadZipFile:
            continue
        mid = _id((d or {}).get("id")) or _id(((d or {}).get("quilt_loader") or {}).get("id"))
        if mid:
            out.append(mid)
    return out


def _quilt(zf: zipfile.ZipFile) -> dict | None:
    d = _json(zf, "quilt.mod.json")
    q = d.get("quilt_loader") if d else None
    mid = _id(q.get("id")) if isinstance(q, dict) else None
    if not mid:
        return None
    meta = q.get("metadata") if isinstance(q.get("metadata"), dict) else {}
    depends = [it for it in q.get("depends", []) if not (isinstance(it, dict) and it.get("optional") is True)] \
        if isinstance(q.get("depends"), list) else []
    mc = d.get("minecraft") if isinstance(d.get("minecraft"), dict) else {}
    ids = [mid, *_ids(q.get("provides"))]
    for nested in _nested_ids(zf):
        if nested not in ids:
            ids.append(nested)
    return {"loader": "quilt", "id": mid, "ids": ids, "version": _text(q.get("version"), 60), "name": _text(meta.get("name")),
            "depends": _ids(depends), "breaks": _ids(q.get("breaks")), "client_only": mc.get("environment") == "client"}


def _toml(zf: zipfile.ZipFile, name: str, loader: str) -> dict | None:
    data = _read(zf, name)
    if data is None:
        return None
    try:
        d = tomllib.loads(data.decode("utf-8-sig"))
    except (tomllib.TOMLDecodeError, UnicodeDecodeError):
        return None
    mods = [m for m in d.get("mods", []) if isinstance(m, dict) and _id(m.get("modId"))] if isinstance(d.get("mods"), list) else []
    if not mods:
        return None
    first = mods[0]
    ids = [m["modId"] for m in mods][:50]
    depends, breaks = [], []
    deps = d.get("dependencies")
    for owner in ids:
        for dep in (deps.get(owner) if isinstance(deps, dict) else None) or []:
            did = _id(dep.get("modId")) if isinstance(dep, dict) else None
            if not did:
                continue
            kind = dep.get("type")
            if kind == "incompatible":
                breaks.append(did)
            elif kind == "required" or dep.get("mandatory") is True:
                depends.append(did)
    version = _text(first.get("version"), 60)
    return {"loader": loader, "id": first["modId"], "ids": ids, "version": "" if version.startswith("${") else version,
            "name": _text(first.get("displayName")), "depends": depends, "breaks": breaks, "client_only": False}


def read_mod(path: Path) -> dict:
    """Metadata of every loader a jar supports. `error` is set when the file is not a readable jar."""
    try:
        with zipfile.ZipFile(path) as zf:
            found = (_fabric(zf), _quilt(zf), _toml(zf, "META-INF/mods.toml", "forge"),
                     _toml(zf, "META-INF/neoforge.mods.toml", "neoforge"))
    except (zipfile.BadZipFile, OSError, RuntimeError, NotImplementedError):
        return {"variants": {}, "error": "This file is not a readable .jar"}
    return {"variants": {m["loader"]: m for m in found if m}, "error": None}


def pick(variants: dict[str, dict], accepted: list[str]) -> dict | None:
    """The metadata that applies to an instance: its loader's, else the first one the jar has."""
    for loader in accepted:
        if loader in variants:
            return variants[loader]
    return next(iter(variants.values()), None)
