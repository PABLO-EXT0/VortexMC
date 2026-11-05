"""What another launcher's files say about an instance. Pure: text and dicts in, a `mapped` dict out, nothing touches disk.

Formats, checked against the sources in Nov 2026:
  instance.cfg      Prism/MultiMC settings, key=value. Prism writes it with QSettings (ConfigVersion 1.3, a [General]
                    section, quoted and escaped values); MultiMC and old Prism files are plain lines. A setting counts
                    only when its gate is on (OverrideMemory, OverrideJavaArgs, OverrideJavaLocation, OverrideWindow):
                    with the gate off the launcher ignores the stored value, so this does too.
  mmc-pack.json     formatVersion 1, components[] of {uid, version, cachedVersion, disabled}. Loader uids are Prism's
                    own KNOWN_MODLOADERS table.
  launcher_profiles.json   profiles{id: {name, type, lastVersionId, gameDir, javaDir, javaArgs, resolution}}. Only those
                    fields are read: the file can also hold clientToken and authenticationDatabase, which are never touched.
  version JSON      versions/<id>/<id>.json: `inheritsFrom` and `libraries[].name` name Minecraft and the loader.
"""
from __future__ import annotations

import json
import re
from typing import Any, Callable

from .instances import MEMORY_RANGE, SIZE_RANGE, split_args

MMC_LOADERS = {"net.fabricmc.fabric-loader": "fabric", "org.quiltmc.quilt-loader": "quilt", "net.minecraftforge": "forge",
               "net.neoforged": "neoforge"}
MMC_UNSUPPORTED = {"com.mumfrey.liteloader": "LiteLoader", "com.cleanroommc": "Cleanroom", "net.legacyfabric.fabric-loader": "Legacy Fabric"}
MMC_PLAIN = ("net.minecraft", "org.lwjgl", "org.lwjgl3", "net.fabricmc.intermediary", "org.quiltmc.hashed", "net.java.dev.jna")
COMMAND_KEYS = ("PreLaunchCommand", "WrapperCommand", "PostExitCommand")
MAX_ARGS = 4000
_LIB_LOADERS = {"net.fabricmc:fabric-loader": "fabric", "org.quiltmc:quilt-loader": "quilt", "net.neoforged:neoforge": "neoforge",
                "net.neoforged:forge": "neoforge", "net.minecraftforge:forge": "forge", "net.minecraftforge:fmlloader": "forge"}
_LIB_UNSUPPORTED = {"optifine:optifine": "OptiFine", "com.mumfrey:liteloader": "LiteLoader", "com.cleanroommc:cleanroom": "Cleanroom"}
_ID_PATTERNS = ((re.compile(r"^fabric-loader-(?P<lv>[^-]+)-(?P<mc>.+)$"), "fabric"), (re.compile(r"^quilt-loader-(?P<lv>[^-]+)-(?P<mc>.+)$"), "quilt"),
                (re.compile(r"^neoforge-(?P<lv>.+)$"), "neoforge"), (re.compile(r"^(?P<mc>\d[\w.]*)-forge-?(?P<lv>[\w.]+)$", re.I), "forge"))
_MEMORY = re.compile(r"^-xmx(\d+)([kmg]?)$", re.I)
_LATEST = {"latest-release": "release", "latest-snapshot": "snapshot"}
_ESCAPES = {"n": "\n", "t": "\t", "r": "\r"}


def blank() -> dict:
    return {"name": "", "mc_version": "", "latest": "", "loader": "", "loader_version": "", "memory_mb": 0, "width": 0, "height": 0,
            "jvm_args": "", "java_path": "", "commands": [], "unsupported": []}


def _unescape(value: str) -> str:
    """QSettings and the older INI writer escape with backslashes; an unknown escape is the character itself."""
    out, i = [], 0
    while i < len(value):
        c = value[i]
        if c == "\\" and i + 1 < len(value):
            i += 1
            out.append(_ESCAPES.get(value[i], value[i]))
        else:
            out.append(c)
        i += 1
    return "".join(out)


def parse_cfg(text: str) -> dict[str, str]:
    """instance.cfg is `key=value` lines, perhaps under [General]. Only short values are kept."""
    out = {}
    for line in text.splitlines()[:500]:
        if "=" in line and not line.lstrip().startswith(("#", ";", "[")):
            k, v = line.split("=", 1)
            v = v.strip()
            quoted = len(v) >= 2 and v[0] == v[-1] == '"'
            out[k.strip()[:40]] = _unescape(v[1:-1] if quoted else v)[:MAX_ARGS + 1]
    return out


def _on(cfg: dict[str, str], key: str) -> bool:
    return cfg.get(key, "").strip().lower() == "true"


def _size(value: Any) -> int:
    """A window size only if VortexMC could store it; anything else means "use the default"."""
    n = int(value) if isinstance(value, str) and value.isdigit() else value
    return n if isinstance(n, int) and not isinstance(n, bool) and SIZE_RANGE[0] <= n <= SIZE_RANGE[1] else 0


def _memory(value: Any) -> int:
    n = int(value) if isinstance(value, str) and value.isdigit() else value
    return n if isinstance(n, int) and not isinstance(n, bool) and MEMORY_RANGE[0] <= n <= MEMORY_RANGE[1] else 0


def memory_from_args(text: str) -> tuple[int, str]:
    """(megabytes from -Xmx, the arguments without -Xmx/-Xms). VortexMC sets memory itself, so they must not be doubled."""
    try:
        words = split_args(text)
    except Exception:   # unparsable text is shown and refused later, not here
        return 0, text.strip()
    mb, kept = 0, []
    for word in words:
        m = _MEMORY.match(word)
        if m:
            unit = {"k": 1 / 1024, "m": 1, "g": 1024, "": 1 / 1024 ** 2}[m[2].lower()]
            mb = int(int(m[1]) * unit)
        elif not word.lower().startswith("-xms"):
            kept.append(word)
    return mb, " ".join(f'"{w}"' if " " in w else w for w in kept)


def _pack_components(pack: Any) -> list[dict]:
    if not isinstance(pack, dict) or pack.get("formatVersion", 1) != 1 or not isinstance(pack.get("components"), list):
        return []
    return [c for c in pack["components"] if isinstance(c, dict) and isinstance(c.get("uid"), str) and not c.get("disabled")]


def map_mmc(pack: Any, cfg: dict[str, str]) -> dict:
    """An instance from mmc-pack.json + instance.cfg."""
    out = blank()
    for c in _pack_components(pack):
        uid = c["uid"]
        ver = c.get("version") or c.get("cachedVersion") or ""
        ver = ver if isinstance(ver, str) else ""
        if uid == "net.minecraft":
            out["mc_version"] = ver
        elif uid in MMC_LOADERS:
            out["loader"], out["loader_version"] = MMC_LOADERS[uid], ver
        elif uid in MMC_UNSUPPORTED:
            out["unsupported"].append(MMC_UNSUPPORTED[uid])
        elif uid not in MMC_PLAIN and not c.get("dependencyOnly"):
            out["unsupported"].append(str(c.get("cachedName") or uid)[:60])
    out["name"] = cfg.get("name", "")[:64]
    if _on(cfg, "OverrideJavaArgs"):
        out["jvm_args"] = cfg.get("JvmArgs", "").strip()
    if _on(cfg, "OverrideJavaLocation"):
        out["java_path"] = cfg.get("JavaPath", "").strip()
    if _on(cfg, "OverrideMemory"):
        out["memory_mb"] = _memory(cfg.get("MaxMemAlloc", ""))
    if _on(cfg, "OverrideWindow"):
        out["width"], out["height"] = _size(cfg.get("MinecraftWinWidth", "")), _size(cfg.get("MinecraftWinHeight", ""))
    out["commands"] = [{"name": k, "value": cfg[k][:200]} for k in COMMAND_KEYS if cfg.get(k)]
    return out


def _strip_forge(version: str, mc: str) -> str:
    """Forge names itself `1.20.1-47.3.0` in version files and `47.3.0` everywhere else, old builds also with a -1.7.10 tail."""
    v = version[len(mc) + 1:] if mc and version.startswith(f"{mc}-") else version
    return v[:-len(mc) - 1] if mc and v.endswith(f"-{mc}") else v


def read_loader(version_id: str, read: Callable[[str], Any]) -> dict:
    """{mc_version, loader, loader_version, unsupported} from a version id. `read(id)` gives that version's JSON or None
    (it may not be on disk, and every value in it is untrusted). inheritsFrom is walked a few steps, never in a loop."""
    out = {"mc_version": "", "loader": "", "loader_version": "", "unsupported": []}
    current, seen, libraries = version_id, set(), []
    while current and current not in seen and len(seen) < 4:
        seen.add(current)
        data = read(current)
        if not isinstance(data, dict):
            break
        libs = data.get("libraries")
        libraries += [x["name"] for x in libs[:2000] if isinstance(x, dict) and isinstance(x.get("name"), str)] if isinstance(libs, list) else []
        parent = data.get("inheritsFrom")
        if not isinstance(parent, str) or not parent:
            jar = data.get("jar")
            out["mc_version"] = jar if isinstance(jar, str) and jar else current
            break
        out["mc_version"], current = parent, parent
    for name in libraries:
        parts = name.split(":")
        if len(parts) < 3:
            continue
        key = f"{parts[0]}:{parts[1]}"
        if key.lower() in _LIB_UNSUPPORTED:
            label = _LIB_UNSUPPORTED[key.lower()]
            if label not in out["unsupported"]:
                out["unsupported"].append(label)
        elif key in _LIB_LOADERS and not out["loader"]:
            out["loader"], out["loader_version"] = _LIB_LOADERS[key], parts[2]
    if not out["loader"]:                 # no version file: the launcher's own naming still says a lot
        for pattern, loader in _ID_PATTERNS:
            m = pattern.match(version_id)
            if m:
                groups = m.groupdict()
                out["loader"], out["loader_version"] = loader, groups["lv"]
                out["mc_version"] = out["mc_version"] or groups.get("mc", "")
                break
    if out["loader"] in ("forge", "neoforge"):
        out["loader_version"] = _strip_forge(out["loader_version"], out["mc_version"])
    if not out["mc_version"] and not any(p.match(version_id) for p, _ in _ID_PATTERNS):
        out["mc_version"] = version_id    # a plain id such as 1.21.1 that was never played from here
    return out


def map_profile(profile: Any, read: Callable[[str], Any]) -> dict | None:
    """An installation from launcher_profiles.json, or None when the entry is unusable."""
    if not isinstance(profile, dict) or not isinstance(profile.get("lastVersionId"), str) or not profile["lastVersionId"]:
        return None
    version_id = profile["lastVersionId"].strip()[:120]
    out = blank()
    kind = _LATEST.get(version_id) or _LATEST.get(str(profile.get("type")))
    out["name"] = profile["name"].strip()[:64] if isinstance(profile.get("name"), str) else ""
    if kind:
        out["latest"] = kind
    else:
        out.update(read_loader(version_id, read))
    args = profile.get("javaArgs")
    if isinstance(args, str) and args.strip():
        mb, rest = memory_from_args(args[:MAX_ARGS + 1])
        out["memory_mb"], out["jvm_args"] = _memory(mb), rest
    java = profile.get("javaDir")
    out["java_path"] = java.strip()[:1024] if isinstance(java, str) else ""
    size = profile.get("resolution")
    if isinstance(size, dict):
        out["width"], out["height"] = _size(size.get("width")), _size(size.get("height"))
    return out


def read_profiles(text: str) -> dict[str, dict]:
    """The `profiles` map of launcher_profiles.json; the rest of the file is dropped at once. Bad JSON gives nothing."""
    try:
        data = json.loads(text)
    except ValueError:
        return {}
    profiles = data.get("profiles") if isinstance(data, dict) else None
    return {str(k)[:64]: v for k, v in list(profiles.items())[:200] if isinstance(v, dict)} if isinstance(profiles, dict) else {}
