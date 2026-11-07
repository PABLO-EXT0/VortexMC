"""Where other launchers keep their instances, and what a folder turns out to hold. Reads small metadata files only.

Standard places, checked Nov 2026 (Prism's data-location page, the Minecraft Wiki's .minecraft page). MultiMC is portable,
so its folder is usually found by the picker; the listed places are only the common ones. Prism's instance folder is a
setting (`InstanceDir` in prismlauncher.cfg), and that one key is all that is taken from that file. A launcher's
accounts file sits next to it and is never opened.
"""
from __future__ import annotations

import hashlib
import json
import logging
import os
import stat
import sys
from pathlib import Path
from typing import Any

from ..core.errors import ValidationError
from ..core.security import safe_join
from ..core.sourcetree import is_link
from . import import_launchers as more
from .import_formats import blank, map_mmc, map_profile, parse_cfg, read_profiles

log = logging.getLogger(__name__)

META_LIMIT = 2 * 1024 ** 2         # the largest metadata file read
MAX_INSTANCES = 300
GAME_MARKERS = ("mods", "saves", "config", "options.txt", "resourcepacks", "shaderpacks", "servers.dat")
PROFILE_FILES = ("launcher_profiles.json", "launcher_profiles_microsoft_store.json")
LABELS = {"official": "Minecraft Launcher", "prism": "Prism Launcher", "multimc": "MultiMC", "polymc": "PolyMC", "folder": "Folder",
          "sklauncher": "SKLauncher", "tlauncher": "TLauncher", "crit": "Crit Launcher", "lunar": "Lunar Client", "fastclient": "FastClient"}
MORE = ("sklauncher", "tlauncher", "crit", "lunar", "fastclient")   # services/import_launchers.py
CFG_NAME = {"prism": "prismlauncher.cfg", "multimc": "multimc.cfg", "polymc": "polymc.cfg"}
SKIP_DIRS = {".LAUNCHER_TEMP", "_LAUNCHER_TEMP", ".tmp", "_MMC_TEMP"}


def read_small(path: Path, limit: int = META_LIMIT) -> str | None:
    """A small regular file as text, without following a link. Anything else is None, never an exception."""
    try:
        st = os.lstat(path)
        if is_link(st) or not stat.S_ISREG(st.st_mode) or st.st_size > limit:
            return None
        fd = os.open(path, os.O_RDONLY | getattr(os, "O_BINARY", 0) | getattr(os, "O_NOFOLLOW", 0) | getattr(os, "O_NONBLOCK", 0))
        with os.fdopen(fd, "rb") as f:
            return f.read(limit + 1).decode("utf-8", "replace")
    except OSError:
        return None


def read_json_small(path: Path) -> Any:
    text = read_small(path)
    try:
        return json.loads(text) if text else None
    except ValueError:
        return None


def is_real_dir(path: Path) -> bool:
    try:
        st = os.lstat(path)
    except OSError:
        return False
    return stat.S_ISDIR(st.st_mode) and not is_link(st)


def candidates(platform: str = sys.platform, home: Path | None = None, env: dict | None = None) -> list[tuple[str, Path]]:
    """(launcher kind, folder) for every standard place on this OS. Whether they exist is checked later."""
    home = home or Path.home()
    env = os.environ if env is None else env
    return _base_places(platform, home, env) + [(k, p) for k in MORE for p in more.roots(k, platform, home, env)]


def _base_places(platform: str, home: Path, env) -> list[tuple[str, Path]]:
    if platform == "win32":
        app = Path(env.get("APPDATA") or home / "AppData" / "Roaming")
        return [("official", app / ".minecraft"), ("prism", app / "PrismLauncher"), ("prism", home / "scoop" / "persist" / "prismlauncher"),
                ("polymc", app / "PolyMC"), ("multimc", app / "MultiMC"), ("multimc", home / "MultiMC")]
    if platform == "darwin":
        sup = home / "Library" / "Application Support"
        return [("official", sup / "minecraft"), ("prism", sup / "PrismLauncher"), ("polymc", sup / "PolyMC"), ("multimc", sup / "MultiMC"),
                ("multimc", Path("/Applications/MultiMC.app/Data"))]
    data = Path(env.get("XDG_DATA_HOME") or home / ".local" / "share")
    return [("official", home / ".minecraft"), ("official", home / ".var/app/com.mojang.Minecraft/.minecraft"),
            ("prism", data / "PrismLauncher"), ("prism", home / ".var/app/org.prismlauncher.PrismLauncher/data/PrismLauncher"),
            ("polymc", data / "PolyMC"), ("multimc", data / "multimc"), ("multimc", home / "MultiMC")]


def _source(kind: str, name: str, game: Path | None, mapped: dict, *, key: str, problem: str = "") -> dict:
    digest = hashlib.sha256(f"{kind}\0{key}\0{game}".encode("utf-8", "surrogateescape")).hexdigest()[:16]
    return {"id": digest, "kind": kind, "launcher": LABELS[kind], "name": name[:64], "root": game, "mapped": mapped, "problem": problem}


def game_folder(instance: Path) -> Path | None:
    """Prism's own rule: minecraft/ unless only .minecraft/ exists."""
    plain, dotted = instance / "minecraft", instance / ".minecraft"
    if is_real_dir(dotted) and not plain.exists():
        return dotted
    return plain if is_real_dir(plain) else None


def read_instance(kind: str, folder: Path) -> dict:
    """One Prism/MultiMC instance folder."""
    cfg = parse_cfg(read_small(folder / "instance.cfg") or "")
    mapped = map_mmc(read_json_small(folder / "mmc-pack.json"), cfg)
    if is_real_dir(folder / "jarmods") and any((folder / "jarmods").iterdir()):
        mapped["unsupported"].append("Jar mods")
    game = game_folder(folder)
    problem = "" if game else "It was never started, so it has no game files."
    if not mapped["mc_version"]:
        problem = problem or "Its mmc-pack.json is missing or does not name a Minecraft version."
    return _source(kind, mapped["name"] or folder.name, game, mapped, key=folder.name, problem=problem)


def _instance_root(kind: str, data: Path) -> Path:
    """The instance folder of a launcher data folder: the `InstanceDir` setting if it has one, else instances/."""
    cfg = parse_cfg(read_small(data / CFG_NAME.get(kind, "")) or "") if kind in CFG_NAME else {}
    chosen = cfg.get("InstanceDir", "").strip()
    if not chosen or len(chosen) > 1024:
        return data / "instances"
    path = Path(chosen)
    return path if path.is_absolute() else data / chosen


def list_instances(kind: str, root: Path) -> list[dict]:
    out = []
    try:
        names = sorted(e.name for e in os.scandir(root))
    except OSError:
        return out
    for name in names:
        folder = root / name
        if name in SKIP_DIRS or not is_real_dir(folder) or not (folder / "instance.cfg").is_file() and not (folder / "mmc-pack.json").is_file():
            continue
        out.append(read_instance(kind, folder))
        if len(out) >= MAX_INSTANCES:
            break
    return out


def _game_dir(mc_root: Path, value: Any) -> tuple[Path | None, str]:
    """(the game folder of a profile, problem). An installation can live anywhere, so it is a source root of its own."""
    if not isinstance(value, str) or not value.strip():
        return mc_root, ""
    path = Path(value.strip())
    try:
        path = path if path.is_absolute() else safe_join(mc_root, value.strip())
    except ValidationError:
        return None, "Its game directory setting is not a safe path."
    return (path, "") if path.is_dir() else (None, "Its game directory no longer exists.")


def read_official(mc_root: Path) -> list[dict]:
    """One source per installation. Only name, version and launch settings are read from the profile file."""
    out, seen = [], set()

    def read_version(version_id: str) -> Any:
        try:
            return read_json_small(safe_join(mc_root, f"versions/{version_id}/{version_id}.json"))
        except ValidationError:     # a version id is untrusted text: "../../x" must not leave versions/
            return None
    for file in PROFILE_FILES:
        for key, profile in read_profiles(read_small(mc_root / file, 8 * META_LIMIT) or "").items():
            if key in seen:
                continue
            seen.add(key)
            mapped = map_profile(profile, read_version)
            if mapped is None:
                continue
            if mapped["latest"] == "snapshot" and str(profile.get("lastUsed", "")).startswith("1970"):
                continue            # the launcher lists this one even if nobody ever used it
            game, problem = _game_dir(mc_root, profile.get("gameDir"))
            name = mapped["name"] or {"release": "Latest release", "snapshot": "Latest snapshot"}.get(mapped["latest"], key)
            out.append(_source("official", name, game, mapped, key=key, problem=problem))
    return out


def read_more(kind: str, place: Path) -> list[dict]:
    """One of the launchers in import_launchers.py, as sources. TLauncher's label is only used when the folder has
    TLauncher's own files; plain per-version game folders of the official launcher are listed as that launcher."""
    if kind == "crit":
        rows = more.read_crit(place, read_json_small, is_real_dir)
    elif kind == "sklauncher":
        rows = more.read_sklauncher(place, read_small, read_json_small, is_real_dir)
    elif kind == "tlauncher":
        rows = more.read_tlauncher(place, read_small, read_json_small, is_real_dir)
    elif kind == "fastclient":
        rows = more.read_fastclient(place, read_small, read_json_small, is_real_dir)
    elif kind == "lunar":
        rows = more.read_lunar(place, read_small, is_real_dir)
    else:
        return []
    if kind == "tlauncher" and not _is_tlauncher(place):
        kind = "official"
    return [_source(kind, name, game, mapped, key=f"{kind}:{key}", problem=problem) for name, game, mapped, key, problem in rows]


def _is_tlauncher(mc_root: Path) -> bool:
    try:
        return any(e.name.lower().startswith("tlauncher") for e in os.scandir(mc_root))
    except OSError:
        return False


def _has_game_files(folder: Path) -> bool:
    return any((folder / m).exists() for m in GAME_MARKERS)


def classify(folder: Path, kind_hint: str = "") -> list[dict]:
    """Every instance a folder holds, whatever kind of folder it is. Empty when it holds no Minecraft data."""
    if (folder / "instance.cfg").is_file() or (folder / "mmc-pack.json").is_file():
        return [read_instance("prism", folder)]
    if folder.name in ("minecraft", ".minecraft") and (folder.parent / "mmc-pack.json").is_file():
        return [read_instance("prism", folder.parent)]
    if (folder / "instance.json").is_file() and is_real_dir(folder / "game"):                      # one Crit instance
        found = [s for s in read_more("crit", folder.parent.parent) if s["root"] and s["root"].parent == folder]
        if found:
            return found
    shape = _more_shape(folder)
    if shape:
        found = read_more(shape, folder)
        if found:
            return found
    if any((folder / f).is_file() for f in PROFILE_FILES):
        found = read_official(folder) + _without(read_more("tlauncher", folder), read_official(folder))
        if found:
            return found
    if is_real_dir(folder / "instances") or any((folder / c).is_file() for c in CFG_NAME.values()):
        kind = kind_hint or next((k for k, c in CFG_NAME.items() if (folder / c).is_file()), "prism")
        found = list_instances(kind, _instance_root(kind, folder))
        if found:
            return found
    found = list_instances(kind_hint or "prism", folder)
    if found:
        return found
    if _has_game_files(folder):
        return [_source("folder", folder.name or "Imported", folder, blank(), key="folder")]
    return []


def _more_shape(folder: Path) -> str:
    """Which of the extra launchers a picked folder belongs to, by name and contents. Empty when none."""
    name = folder.name.lower()
    if name in (".lunarclient", "lunarclient") or (is_real_dir(folder / "profiles") and is_real_dir(folder / "offline")):
        return "lunar"
    if name in (".fastclient", "fastclient"):
        return "fastclient"
    if name in (".sklauncher", "sklauncher"):
        return "sklauncher"
    if name in ("launcher_data", "crit-launcher") or any((p / "instance.json").is_file() for p in _first_dirs(folder / "instances")):
        return "crit"
    return ""


def _first_dirs(folder: Path, limit: int = 20) -> list[Path]:
    try:
        return [Path(e.path) for _, e in zip(range(limit), os.scandir(folder)) if e.is_dir(follow_symlinks=False)]
    except OSError:
        return []


def _without(extra: list[dict], have: list[dict]) -> list[dict]:
    """extra minus any source whose game folder is already listed (an official profile may point at the same folder)."""
    roots = {str(s["root"]) for s in have if s["root"]}
    return [s for s in extra if str(s["root"]) not in roots]


def detect(places: list[tuple[str, Path]]) -> list[dict]:
    """Everything found in the standard places. One unreadable place never hides the others."""
    out, seen = [], set()
    for kind, place in places:
        try:
            if not is_real_dir(place) and not place.is_dir():
                continue
            found = (read_official(place) if kind == "official" else read_more(kind, place) if kind in MORE
                     else list_instances(kind, _instance_root(kind, place)))
        except (OSError, ValueError, RuntimeError) as e:
            log.info("Could not read %s: %s", kind, e)
            continue
        for s in _without(found, out):
            if s["id"] not in seen:
                seen.add(s["id"])
                out.append(s)
    return out
