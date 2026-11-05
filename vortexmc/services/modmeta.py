"""Read what a mod jar says about itself (Fabric, Quilt, Forge, NeoForge) without extracting anything.

A jar is untrusted: only a few fixed members are opened, each read is size-capped (header sizes can lie, so
the cap is on the bytes actually read), and every string that comes out is length-limited and shape-checked.

meta shape: {loader, id, ids (everything it provides), version, name, depends [id], breaks [id], client_only,
             needs [{id, range}] (required, with their version ranges), incompat [{id, range, hard}], side}
Ranges are kept as written: Fabric/Quilt use semver predicates (str or list of str), Forge/NeoForge use Maven
intervals. `side` is "client", "server" or "both". health_ranges.py judges them.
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

from ..core.errors import ValidationError
from ..core.security import open_jar

MAX_META = 1 << 20          # 1 MiB per metadata file
MAX_NESTED = 8 << 20        # nested jars (jar-in-jar) are read only for their own id
MAX_NESTED_COUNT = 100
MAX_NESTED_TOTAL = 32 << 20  # everything read from nested jars in one file
NESTED_DIRS = ("META-INF/jars/", "META-INF/jarjar/")   # Fabric/Quilt, Forge/NeoForge
ID = re.compile(r"^[A-Za-z0-9_.\-]{1,100}\Z")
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


def _spec(value: Any) -> Any:
    """A version range as written: one string or a short list of strings, each length-limited. "*" when absent."""
    if isinstance(value, str):
        return value.strip()[:80] or "*"
    if isinstance(value, list):
        out = [v.strip()[:80] for v in value if isinstance(v, str) and v.strip()][:20]
        return out or "*"
    return "*"


def _pairs(items: Any, key: str = "versions") -> list[dict]:
    """[{id, range}] from {id: range}, or from a list of ids / {id, <key>} objects."""
    out = []
    if isinstance(items, dict):
        items = [{"id": k, key: v} for k, v in items.items()]
    for it in items if isinstance(items, list) else []:
        mid = _id(it.get("id") if isinstance(it, dict) else it)
        if mid:
            out.append({"id": mid, "range": _spec(it.get(key) if isinstance(it, dict) else None)})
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
    hard, soft = _pairs(d.get("breaks"), "range"), _pairs(d.get("conflicts"), "range")
    return {"loader": "fabric", "id": mid, "ids": ids, "version": _text(d.get("version"), 60), "name": _text(d.get("name")),
            "depends": _ids(d.get("depends")), "breaks": _ids(d.get("breaks")) + _ids(d.get("conflicts")),
            "client_only": env == "client", "needs": _pairs(d.get("depends"), "range"),
            "incompat": [{**x, "hard": True} for x in hard] + [{**x, "hard": False} for x in soft],
            "side": {"client": "client", "server": "server"}.get(env, "both")}


def _nested_ids(zf: zipfile.ZipFile) -> list[str]:
    """Ids of jars bundled inside (Fabric API ships its modules this way; Forge calls it JarJar)."""
    out, budget = [], MAX_NESTED_TOTAL
    names = [n for n in zf.namelist() if n.startswith(NESTED_DIRS) and n.endswith(".jar")][:MAX_NESTED_COUNT]
    for name in names:
        data = _read(zf, name, min(MAX_NESTED, budget))
        if data is None:
            continue
        budget -= len(data)
        try:
            with zipfile.ZipFile(io.BytesIO(data)) as inner:
                out.extend(_own_ids(inner))
        except (zipfile.BadZipFile, NotImplementedError, RuntimeError):
            continue
    return out


def _own_ids(inner: zipfile.ZipFile) -> list[str]:
    """The mod ids a nested jar declares itself (no nesting further)."""
    d = _json(inner, "fabric.mod.json") or _json(inner, "quilt.mod.json")
    mid = _id((d or {}).get("id")) or _id(((d or {}).get("quilt_loader") or {}).get("id"))
    if mid:
        return [mid]
    found = []
    for name in ("META-INF/mods.toml", "META-INF/neoforge.mods.toml"):
        data = _read(inner, name)
        try:
            toml = tomllib.loads(data.decode("utf-8-sig")) if data else {}
        except (tomllib.TOMLDecodeError, UnicodeDecodeError):
            continue
        found += [m["modId"] for m in toml.get("mods", []) if isinstance(m, dict) and _id(m.get("modId"))] \
            if isinstance(toml.get("mods"), list) else []
    return found[:20]


def _quilt(zf: zipfile.ZipFile) -> dict | None:
    d = _json(zf, "quilt.mod.json")
    q = d.get("quilt_loader") if d else None
    mid = _id(q.get("id")) if isinstance(q, dict) else None
    if not mid:
        return None
    meta = q.get("metadata") if isinstance(q.get("metadata"), dict) else {}
    depends = [it for it in q.get("depends", []) if not (isinstance(it, dict) and (it.get("optional") is True or it.get("unless")))] \
        if isinstance(q.get("depends"), list) else []
    breaks = [it for it in q.get("breaks", []) if not (isinstance(it, dict) and it.get("unless"))] \
        if isinstance(q.get("breaks"), list) else []
    env = mc.get("environment") if (mc := d.get("minecraft")) and isinstance(mc, dict) else None
    ids = [mid, *_ids(q.get("provides"))]
    for nested in _nested_ids(zf):
        if nested not in ids:
            ids.append(nested)
    return {"loader": "quilt", "id": mid, "ids": ids, "version": _text(q.get("version"), 60), "name": _text(meta.get("name")),
            "depends": _ids(depends), "breaks": _ids(q.get("breaks")), "client_only": env == "client",
            "needs": _pairs(depends), "incompat": [{**x, "hard": True} for x in _pairs(breaks)],
            "side": {"client": "client", "dedicated_server": "server"}.get(env, "both")}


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
    depends, breaks, needs, incompat, sides = [], [], [], [], set()
    deps = d.get("dependencies")
    for owner in ids:
        for dep in (deps.get(owner) if isinstance(deps, dict) else None) or []:
            did = _id(dep.get("modId")) if isinstance(dep, dict) else None
            if not did:
                continue
            kind = str(dep.get("type", "")).lower()
            rng = _spec(dep.get("versionRange"))
            if did == "minecraft":
                sides.add(str(dep.get("side", "BOTH")).upper())
            if kind in ("incompatible", "discouraged"):
                breaks.append(did) if kind == "incompatible" else None
                incompat.append({"id": did, "range": rng, "hard": kind == "incompatible"})
            elif kind == "required" or (not kind and dep.get("mandatory") is True):
                depends.append(did)
                needs.append({"id": did, "range": rng})
    side = "client" if sides == {"CLIENT"} else "server" if sides == {"SERVER"} else "both"
    for nested in _nested_ids(zf):
        if nested not in ids:
            ids.append(nested)
    version = _text(first.get("version"), 60)
    return {"loader": loader, "id": first["modId"], "ids": ids, "version": "" if version.startswith("${") else version,
            "name": _text(first.get("displayName")), "depends": depends, "breaks": breaks, "client_only": side == "client",
            "needs": needs[:200], "incompat": incompat[:200], "side": side}


def read_mod(path: Path) -> dict:
    """Metadata of every loader a jar supports. `error` is set when the file is not a readable jar."""
    try:
        with open_jar(path) as zf:
            found = (_fabric(zf), _quilt(zf), _toml(zf, "META-INF/mods.toml", "forge"),
                     _toml(zf, "META-INF/neoforge.mods.toml", "neoforge"))
    except (ValidationError, zipfile.BadZipFile, OSError, RuntimeError, NotImplementedError):
        return {"variants": {}, "error": "This file is not a readable .jar"}
    return {"variants": {m["loader"]: m for m in found if m}, "error": None}


def pick(variants: dict[str, dict], accepted: list[str]) -> dict | None:
    """The metadata that applies to an instance: its loader's, else the first one the jar has."""
    for loader in accepted:
        if loader in variants:
            return variants[loader]
    return next(iter(variants.values()), None)
