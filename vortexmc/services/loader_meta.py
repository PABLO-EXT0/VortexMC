"""Loader version lists for Fabric, Quilt, Forge and NeoForge. Cached; a stale copy stands in offline."""
from __future__ import annotations

import logging
import re
import time
import xml.etree.ElementTree as ET
from pathlib import Path
from typing import Any, Callable

from ..core.errors import NetworkError, NotFoundError, ValidationError
from ..core.fsutil import read_json, write_json
from .net import fetch_bytes, fetch_json

log = logging.getLogger(__name__)

LOADERS = {"fabric": "Fabric", "quilt": "Quilt", "forge": "Forge", "neoforge": "NeoForge"}
FABRIC_META = "https://meta.fabricmc.net/v2"
QUILT_META = "https://meta.quiltmc.org/v3"
FORGE_MAVEN = "https://maven.minecraftforge.net"
FORGE_PROMOS = "https://files.minecraftforge.net/net/minecraftforge/forge/promotions_slim.json"
NEO_MAVEN = "https://maven.neoforged.net/releases"
TTL = 3600
SAFE = re.compile(r"^[A-Za-z0-9][A-Za-z0-9._+-]{0,63}\Z")
PRE = re.compile(r"(alpha|beta|pre|rc|snapshot)", re.I)


def check_loader(loader: Any) -> str:
    if loader not in LOADERS:
        raise ValidationError(f"Unknown loader: {loader}")
    return loader


def check_id(value: Any, what: str) -> str:
    if not isinstance(value, str) or not SAFE.match(value):
        raise ValidationError(f"Bad {what}")
    return value


def sort_key(version: str) -> tuple:
    return tuple(int(n) for n in re.findall(r"\d+", version.split("-")[0]))


def neoforge_minecraft(version: str) -> str | None:
    """21.1.265 is Minecraft 1.21.1, 21.0.x is 1.21, 26.1.2.126 is 26.1.2, 26.3.0.x is 26.3."""
    base = version.split("-")[0]
    parts = base.split(".")
    if "+" in version or not all(p.isdigit() for p in parts):
        return None
    if len(parts) == 3:
        return f"1.{parts[0]}" + ("" if parts[1] == "0" else f".{parts[1]}")
    if len(parts) == 4:
        return f"{parts[0]}.{parts[1]}" + ("" if parts[2] == "0" else f".{parts[2]}")
    return None


def parse_profiles(data: object, quilt: bool) -> list[dict]:
    """Fabric and Quilt answer with [{loader: {version, ...}, ...}], newest first."""
    out = []
    for entry in data if isinstance(data, list) else []:
        loader = entry.get("loader") if isinstance(entry, dict) else None
        version = loader.get("version") if isinstance(loader, dict) else None
        if not isinstance(version, str) or not SAFE.match(version):
            continue
        stable = not PRE.search(version) if quilt else bool(loader.get("stable", True))
        out.append({"version": version, "stable": stable})
    return out


def maven_versions(xml_text: bytes) -> list[str]:
    if b"<!DOCTYPE" in xml_text or b"<!ENTITY" in xml_text:     # maven metadata never needs them; entity bombs do
        raise NetworkError("The version list sent invalid data")
    try:
        root = ET.fromstring(xml_text)
    except ET.ParseError as e:
        raise NetworkError("The version list sent invalid data") from e
    return [v.text.strip() for v in root.iter("version") if v.text and SAFE.match(v.text.strip())]


def forge_index(versions: list[str], promos: dict) -> dict[str, list[dict]]:
    index: dict[str, list[dict]] = {}
    for full in versions:
        mc, _, rest = full.partition("-")
        if not rest:
            continue
        index.setdefault(mc, []).append({"version": rest.split("-")[0], "artifact": full, "module": "forge", "stable": True})
    for mc, rows in index.items():
        rows.sort(key=lambda r: sort_key(r["version"]), reverse=True)
        pick = promos.get(f"{mc}-recommended") or promos.get(f"{mc}-latest")
        for r in rows:
            r["recommended"] = r["version"] == pick
    return index


def neoforge_index(modern: list[str], legacy: list[str]) -> dict[str, list[dict]]:
    index: dict[str, list[dict]] = {}
    for v in modern:
        mc = neoforge_minecraft(v)
        if mc:
            index.setdefault(mc, []).append({"version": v, "artifact": v, "module": "neoforge", "stable": not PRE.search(v)})
    for full in legacy:  # NeoForge for 1.20.1 was published as net.neoforged:forge
        mc, _, rest = full.partition("-")
        if rest:
            index.setdefault(mc, []).append({"version": rest, "artifact": full, "module": "forge", "stable": not PRE.search(rest)})
    for rows in index.values():
        rows.sort(key=lambda r: sort_key(r["version"]), reverse=True)
        best = next((r for r in rows if r["stable"]), rows[0])
        for r in rows:
            r["recommended"] = r is best
    return index


def mark(rows: list[dict]) -> list[dict]:
    """Fabric and Quilt: the newest stable build is the recommended one."""
    best = next((r for r in rows if r["stable"]), rows[0] if rows else None)
    return [{**r, "recommended": r is best} for r in rows]


class LoaderMeta:
    def __init__(self, cache_dir: Path):
        self.dir = cache_dir / "loaders"

    def _get(self, key: str, load: Callable[[], Any], refresh: bool) -> tuple[Any, bool]:
        """(data, stale)."""
        path = self.dir / f"{key}.json"
        cached = read_json(path)
        have = isinstance(cached, dict) and "data" in cached
        if have and not refresh and time.time() - float(cached.get("at", 0)) < TTL:
            return cached["data"], False
        try:
            data = load()
        except NetworkError:
            if have:
                log.warning("Using the saved %s list", key)
                return cached["data"], True
            raise
        write_json(path, {"at": time.time(), "data": data})
        return data, False

    # --- per loader ---
    def _games(self, loader: str, refresh: bool) -> tuple[list[str], bool]:
        if loader in ("fabric", "quilt"):
            base = FABRIC_META if loader == "fabric" else QUILT_META
            def load():
                data, _ = fetch_json(f"{base}/versions/game")
                return [e["version"] for e in data if isinstance(e, dict) and isinstance(e.get("version"), str)] \
                    if isinstance(data, list) else []
            return self._get(f"{loader}-games", load, refresh)
        index, stale = self._index(loader, refresh)
        return sorted(index), stale

    def _index(self, loader: str, refresh: bool) -> tuple[dict[str, list[dict]], bool]:
        if loader == "forge":
            def load():
                try:
                    promos, _ = fetch_json(FORGE_PROMOS)
                except NetworkError:
                    promos = {}  # the list still works without the recommended markers
                table = promos.get("promos") if isinstance(promos, dict) else None
                xml = fetch_bytes(f"{FORGE_MAVEN}/net/minecraftforge/forge/maven-metadata.xml")
                return forge_index(maven_versions(xml), table if isinstance(table, dict) else {})
        else:
            def load():
                modern = maven_versions(fetch_bytes(f"{NEO_MAVEN}/net/neoforged/neoforge/maven-metadata.xml"))
                try:
                    legacy = maven_versions(fetch_bytes(f"{NEO_MAVEN}/net/neoforged/forge/maven-metadata.xml"))
                except NetworkError:
                    legacy = []
                return neoforge_index(modern, legacy)
        return self._get(f"{loader}-index", load, refresh)

    # --- public ---
    def games(self, loader: str, refresh: bool = False) -> dict:
        games, stale = self._games(check_loader(loader), refresh)
        return {"versions": games, "stale": stale}

    def entries(self, loader: str, mc: str, refresh: bool = False) -> tuple[list[dict], bool]:
        check_loader(loader), check_id(mc, "Minecraft version")
        if loader in ("fabric", "quilt"):
            base = FABRIC_META if loader == "fabric" else QUILT_META

            def load():
                data, _ = fetch_json(f"{base}/versions/loader/{mc}")
                return mark(parse_profiles(data, loader == "quilt"))
            return self._get(f"{loader}-{mc}", load, refresh)
        index, stale = self._index(loader, refresh)
        return index.get(mc, []), stale

    def versions(self, loader: str, mc: str, refresh: bool = False) -> dict:
        rows, stale = self.entries(loader, mc, refresh)
        return {"versions": [{"version": r["version"], "stable": r["stable"], "recommended": bool(r.get("recommended"))}
                             for r in rows], "stale": stale}

    def resolve(self, loader: str, mc: str, version: str = "") -> dict:
        """The list entry for a version; an empty version means the recommended one."""
        rows, _ = self.entries(loader, mc)
        if not rows:
            raise NotFoundError(f"{LOADERS[loader]} has no version for Minecraft {mc}")
        if not version:
            return next((r for r in rows if r.get("recommended")), rows[0])
        check_id(version, "loader version")
        for r in rows:
            if r["version"] == version:
                return r
        raise NotFoundError(f"{LOADERS[loader]} {version} is not available for Minecraft {mc}")
