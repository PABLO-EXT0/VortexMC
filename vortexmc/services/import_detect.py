"""What a folder of mods says about itself, when the folder's launcher did not write it down.

Used by the import review. Three clues, strongest first: a launcher's log or profile (already read by the caller), the mod jars
(each says which loaders it was built for, and which Minecraft versions it accepts), and loader folders such as `.fabric`.
Nothing here is trusted blindly: the answer only fills the review's pickers, the person can change every one, and the loader
version is checked against the loader's own list before anything installs. Jars are read with `modmeta` (no extraction, size caps).
"""
from __future__ import annotations

from pathlib import Path
from typing import Callable

from ..core.security import safe_join
from . import health_ranges
from .import_tree import is_mod_jar
from .modmeta import read_mod

MAX_JARS = 80
ORDER = ("fabric", "quilt", "neoforge", "forge")      # a tie goes to the earlier one: Quilt mods also load on Fabric, not the reverse
FOLDER_HINTS = {".fabric": "fabric", ".quilt": "quilt"}
MAX_RELEASES = 120


def read_jars(root: Path, files: list[dict], reader: Callable[[Path], dict] = read_mod, limit: int = MAX_JARS) -> list[dict]:
    """The metadata of up to `limit` mod jars, newest first. A jar that cannot be read is skipped."""
    jars = sorted((f for f in files if is_mod_jar(f["path"])), key=lambda f: -f.get("mtime", 0))[:limit]
    out = []
    for f in jars:
        try:
            info = reader(safe_join(root, f["path"]))
        except Exception:    # noqa: BLE001 - a hostile jar never fails a review
            continue
        if isinstance(info, dict) and info.get("variants"):
            out.append(info["variants"])
    return out


def loader_from_mods(mods: list[dict]) -> tuple[str, dict[str, int]]:
    counts = {k: sum(1 for variants in mods if k in variants) for k in ORDER}
    counts = {k: n for k, n in counts.items() if n}
    if not counts:
        return "", {}
    return max(ORDER, key=lambda k: (counts.get(k, 0), -ORDER.index(k))), counts


def folder_hint(root: Path) -> str:
    for name, loader in FOLDER_HINTS.items():
        if (root / name).is_dir():
            return loader
    return ""


def minecraft_from_mods(mods: list[dict], loader: str, releases: list[str]) -> str:
    """The one release that the most mods accept, with none refusing it. "" when several tie or nothing is clear: a loose range
    such as ">=1.20" fits many versions and proves nothing."""
    ranges = [need["range"] for variants in mods if loader in variants for need in variants[loader].get("needs", []) if need.get("id") == "minecraft"]
    if not ranges:
        return ""
    best, scored = [], -1
    for version in releases[:MAX_RELEASES]:
        verdicts = [health_ranges.matches(loader, spec, version) for spec in ranges]
        if any(v is False for v in verdicts):
            continue
        score = sum(1 for v in verdicts if v is True)
        if score > scored:
            best, scored = [version], score
        elif score == scored:
            best.append(version)
    return best[0] if scored > 0 and len(best) == 1 else ""


def detect(root: Path, files: list[dict], mapped: dict, releases: list[str], reader: Callable[[Path], dict] = read_mod) -> dict:
    """{loader, loader_from, mc_version, mc_from, counts, mods_read}. `from` is stated | mods | folder | "". Stated values stay."""
    mods = read_jars(root, files, reader)
    loader, source, counts = mapped.get("loader") or "", "stated" if mapped.get("loader") else "", {}
    if not loader:
        loader, counts = loader_from_mods(mods)
        source = "mods" if loader else ""
        if not loader and (loader := folder_hint(root)):
            source = "folder"
    mc, mc_from = mapped.get("mc_version") or "", "stated" if mapped.get("mc_version") else ""
    if not mc and loader and releases:
        mc = minecraft_from_mods(mods, loader, releases)
        mc_from = "mods" if mc else ""
    return {"loader": loader, "loader_from": source, "mc_version": mc, "mc_from": mc_from, "counts": counts, "mods_read": len(mods)}
