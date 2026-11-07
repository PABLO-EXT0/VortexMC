"""Instances of more launchers: SKLauncher, TLauncher, Crit Launcher, Lunar Client and FastClient. Reads small metadata
files and the first lines of a game log only; never an accounts file, never anything through a link.

Where they keep things (checked Nov 2026):
- SKLauncher 4.0: its own instances folder (docs.skmedix.pl, "Migrating from 3.2"): %APPDATA%\\.sklauncher\\instances,
  ~/Library/Application Support/sklauncher/instances, ~/.sklauncher/instances. 3.2 used .minecraft profiles, which the
  Minecraft Launcher reader already covers. The layout inside an instance is not documented, so the game folder is found
  by its contents (the instance folder itself, or a .minecraft/minecraft folder in it).
- TLauncher: the standard .minecraft; a version can keep its own mods, config and saves (versions/<id>/ with game
  files). The installation list itself is launcher_profiles.json, read by the Minecraft Launcher reader.
- Crit Launcher: launcher_data next to the program on Windows (installed to %LOCALAPPDATA%\\Programs\\crit launcher),
  $XDG_DATA_HOME/crit-launcher on Linux, or $CRIT_LAUNCHER_DATA. instances/<name>/instance.json + instances/<name>/game/.
- Lunar Client: ~/.lunarclient (%USERPROFILE%\\.lunarclient on Windows). Worlds and packs live in the standard
  .minecraft; what is its own is third-party Fabric mods, found as mods folders under profiles/. Lunar's built-in mods
  are part of Lunar and are not files to bring.
- FastClient: a Fabric launcher; %APPDATA%\\.fastclient, ~/Library/Application Support/.fastclient, ~/.fastclient. The
  folder itself is the default game folder, profiles/<name>/ are the others, versions/ holds version files.

Where a launcher writes no version down, the game's own latest.log says which version and loader last ran. Anything
still unknown is asked for in the review step (needs_version), never guessed.
"""
from __future__ import annotations

import os
import re
from pathlib import Path
from typing import Any, Callable

from ..core.errors import ValidationError
from ..core.security import safe_join
from .import_formats import blank, read_loader

GAME_MARKERS = ("mods", "saves", "config", "options.txt", "resourcepacks", "shaderpacks", "servers.dat")
MAX_FOUND = 300
LOG_LINES = 120
_VERSION = re.compile(r"^\d+\.\d+(?:\.\d+)?$|^\d\dw\d\d[a-z]$")
_LOGS = (
    (re.compile(r"Loading Minecraft (\S+) with Fabric Loader (\S+)"), "fabric"),
    (re.compile(r"Loading Minecraft (\S+) with Quilt Loader (\S+)"), "quilt"),
)
_LOG_ARGS = re.compile(r"ModLauncher running: args \[(.*?)\]")
_LOG_PLAIN = (re.compile(r"Minecraft Version:\s*(\d[\w.\-]*)"), re.compile(r"Loading Minecraft (\d[\w.\-]*)"))
_MODDED_ID = re.compile(r"^(.+?)-(forge|neoforge)-(.+)$")


def roots(kind: str, platform: str, home: Path, env: dict) -> list[Path]:
    """The standard places of one launcher on this OS. Whether they exist is checked later."""
    app = Path(env.get("APPDATA") or home / "AppData" / "Roaming")
    sup = home / "Library" / "Application Support"
    data = Path(env.get("XDG_DATA_HOME") or home / ".local" / "share")
    win, mac = platform == "win32", platform == "darwin"
    if kind == "sklauncher":
        return [app / ".sklauncher"] if win else [sup / "sklauncher"] if mac else [home / ".sklauncher"]
    if kind == "tlauncher":
        return [app / ".minecraft"] if win else [sup / "minecraft"] if mac else [home / ".minecraft"]
    if kind == "crit":
        own = [Path(env["CRIT_LAUNCHER_DATA"])] if env.get("CRIT_LAUNCHER_DATA") else []
        local = Path(env.get("LOCALAPPDATA") or home / "AppData" / "Local")
        return own + ([local / "Programs" / "crit launcher" / "launcher_data"] if win else [] if mac else [data / "crit-launcher"])
    if kind == "lunar":
        return [Path(env.get("USERPROFILE") or home) / ".lunarclient"] if win else [home / ".lunarclient"]
    if kind == "fastclient":
        return [app / ".fastclient"] if win else [sup / ".fastclient"] if mac else [home / ".fastclient"]
    return []


# --- small helpers, all given the shared readers so nothing here opens a file another way ---------------------------

def has_game_files(folder: Path) -> bool:
    return any((folder / m).exists() for m in GAME_MARKERS)


def _dirs(folder: Path, is_dir: Callable[[Path], bool]) -> list[Path]:
    try:
        names = sorted(e.name for e in os.scandir(folder))
    except OSError:
        return []
    return [folder / n for n in names if not n.startswith(".") or n in (".minecraft",) if is_dir(folder / n)][:MAX_FOUND * 2]


def log_facts(game: Path, read_small: Callable[..., str | None]) -> dict:
    """{mc_version, loader, loader_version} from the first lines of logs/latest.log, as far as they say."""
    out = {"mc_version": "", "loader": "", "loader_version": ""}
    text = read_small(game / "logs" / "latest.log", 512 * 1024) or ""
    for line in text.splitlines()[:LOG_LINES]:
        for pattern, loader in _LOGS:
            m = pattern.search(line)
            if m:
                return {"mc_version": m.group(1)[:40], "loader": loader, "loader_version": m.group(2)[:40]}
        m = _LOG_ARGS.search(line)
        if m:
            args = m.group(1)
            version = re.search(r"--version,\s*([^,\]]+)", args)
            target = (re.search(r"--launchTarget,\s*([^,\]]+)", args) or [None, ""])[1].lower()
            vid = version.group(1).strip() if version else ""
            modded = _MODDED_ID.match(vid)
            if modded:
                return {"mc_version": modded.group(1)[:40], "loader": modded.group(2), "loader_version": modded.group(3)[:40]}
            out = {"mc_version": vid[:40] if _VERSION.match(vid) else "", "loader": "neoforge" if "neoforge" in target else "forge", "loader_version": ""}
        if not out["mc_version"]:
            for pattern in _LOG_PLAIN:
                m = pattern.search(line)
                if m and _VERSION.match(m.group(1)):
                    out["mc_version"] = m.group(1)
    return out


def _mapped(name: str, facts: dict) -> dict:
    m = blank()
    m["name"] = name[:64]
    for key in ("mc_version", "loader", "loader_version"):
        m[key] = str(facts.get(key) or "")[:40]
    m["unsupported"] = list(facts.get("unsupported") or [])
    return m


def _version_reader(root: Path, read_json_small: Callable[[Path], Any]) -> Callable[[str], Any]:
    def read(version_id: str) -> Any:
        try:
            return read_json_small(safe_join(root, f"versions/{version_id}/{version_id}.json"))
        except ValidationError:       # a version id is untrusted text: "../x" must not leave versions/
            return None
    return read


# --- the readers. Each returns (name, game folder or None, mapped, key, problem) rows; import_sources makes sources. --

def read_crit(root: Path, read_json_small, is_dir) -> list[tuple]:
    rows = []
    for folder in _dirs(root / "instances", is_dir):
        meta = read_json_small(folder / "instance.json")
        if not isinstance(meta, dict):
            continue
        loader = str(meta.get("loader") or "").lower()
        name = str(meta.get("name") or folder.name)
        game = folder / "game" if is_dir(folder / "game") else None
        facts = {"mc_version": meta.get("version") if isinstance(meta.get("version"), str) else "",
                 "loader": loader if loader in ("fabric", "quilt", "forge", "neoforge") else "",
                 "loader_version": meta.get("loader_version") if isinstance(meta.get("loader_version"), str) else ""}
        problem = "" if game else "It was never started, so it has no game files."
        if loader == "horizon":
            problem = "A Horizon instance: set Horizon up from the Horizon page in VortexMC instead."
        rows.append((name, game, _mapped(name, facts), folder.name, problem))
    return rows[:MAX_FOUND]


def read_sklauncher(root: Path, read_small, read_json_small, is_dir) -> list[tuple]:
    rows = []
    for folder in _dirs(root / "instances", is_dir):
        game = next((g for g in (folder, folder / ".minecraft", folder / "minecraft") if is_dir(g) and has_game_files(g)), None)
        if game is None:
            continue
        facts = log_facts(game, read_small)
        for meta_file in sorted(folder.glob("*.json"))[:8] if not facts["mc_version"] else []:
            meta = read_json_small(meta_file)
            vid = next((meta[k] for k in ("lastVersionId", "versionId", "gameVersion", "mcVersion", "version")
                        if isinstance(meta, dict) and isinstance(meta.get(k), str) and meta[k]), "")
            if vid:
                facts = {**read_loader(vid[:120], lambda _v: None), **{k: v for k, v in facts.items() if v}}
                break
        rows.append((folder.name, game, _mapped(folder.name, facts), folder.name, ""))
    return rows[:MAX_FOUND]


def read_tlauncher(mc_root: Path, read_small, read_json_small, is_dir) -> list[tuple]:
    """Versions that keep their own game files (mods, saves...) in versions/<id>/."""
    rows, read = [], _version_reader(mc_root, read_json_small)
    for folder in _dirs(mc_root / "versions", is_dir):
        if not has_game_files(folder):
            continue
        facts = read_loader(folder.name[:120], read)
        if not facts.get("loader") or not facts.get("mc_version"):
            logged = log_facts(folder, read_small)
            facts = {**facts, **{k: v for k, v in logged.items() if v}}
        rows.append((folder.name, folder, _mapped(folder.name, facts), f"versions/{folder.name}", ""))
    return rows[:MAX_FOUND]


def read_fastclient(root: Path, read_small, read_json_small, is_dir) -> list[tuple]:
    rows, read = [], _version_reader(root, read_json_small)
    versions = [p.name for p in _dirs(root / "versions", is_dir)]

    def facts_for(game: Path, hint: str) -> dict:
        facts = log_facts(game, read_small)
        if facts["mc_version"]:
            return facts
        vid = hint if hint in versions else versions[0] if len(versions) == 1 else ""
        return read_loader(vid, read) if vid else facts
    if has_game_files(root):
        rows.append(("FastClient", root, _mapped("FastClient", facts_for(root, "")), "__root__", ""))
    for folder in _dirs(root / "profiles", is_dir):
        if has_game_files(folder):
            rows.append((folder.name, folder, _mapped(folder.name, facts_for(folder, folder.name)), f"profiles/{folder.name}", ""))
    return rows[:MAX_FOUND]


def read_lunar(root: Path, read_small, is_dir) -> list[tuple]:
    """Third-party Fabric mods: every mods folder (with jars) under profiles/, a few levels deep. The Minecraft version is
    the version-looking folder name on the way, if there is one."""
    rows, stack = [], [(root / "profiles", 0, "")]
    while stack and len(rows) < MAX_FOUND:
        folder, depth, version = stack.pop()
        for child in _dirs(folder, is_dir):
            here = child.name if _VERSION.match(child.name) else version
            if child.name == "mods":
                try:
                    jars = any(e.name.endswith(".jar") for e in os.scandir(child))
                except OSError:
                    jars = False
                if jars:
                    label = " ".join(p for p in child.parent.relative_to(root / "profiles").parts if p)[:60] or "Lunar Client"
                    facts = {"mc_version": here, "loader": "fabric", "loader_version": ""}
                    rows.append((f"Lunar Client {label}".strip(), child.parent, _mapped(f"Lunar Client {label}", facts), str(child.parent.relative_to(root)), ""))
            elif depth < 4:
                stack.append((child, depth + 1, here))
    return sorted(rows, key=lambda r: r[0].lower())
