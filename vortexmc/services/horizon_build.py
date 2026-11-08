"""What a native build will be: which commit, which key, how long. Pure decisions, no tools run here.

Rules are Horizon's docs/native-mods.md, with one stricter default: where its launcher stops and offers "Build anyway", VortexMC
refuses and names the mods until the player picks a way to try (`horizon_profiles` strategies), because an untested combination
is compiled and run. Picking one is opt-in for that build only and goes into the trust fingerprint.
A mod with `hooks` builds on any Horizon whose hook points are new enough, so it does not pin.
"""
from __future__ import annotations

import hashlib
import json
import re
from dataclasses import dataclass, field
from pathlib import Path
from typing import Callable

from ..core.errors import VortexError
from ..core.fsutil import read_json
from .horizon_bundle import Native

PREFIX = "native-"
VERSION = re.compile(r"^native-[0-9a-f]{7}-[0-9a-f]{12}\Z")
MIXINS_DEFAULT = "e8cd0aa38cffef49cb2e088ef716baa107148c02"   # upstream's MIXINS_REV: for a bundle that names none
HOOKS_FILE = "crates/horizon-client/src/game/native_hooks.rs"
HOOKS_LINE = re.compile(r"pub\(crate\) const NATIVE_HOOKS_API: u32 = (\d+);")
RECORD = "native-mods.json"
GIB = 1024 ** 3
FIRST_BUILD = {"minutes": (20, 30), "bytes": 6 * GIB}          # docs: 3.5-12 min on fast machines, "20 to 30" promised to players
WINDOWS_TOOLS = int(1.3 * GIB)
REBUILD = {"minutes": (1, 4), "bytes": 2 * GIB}
UP_TO_DATE = {"minutes": (0, 0), "bytes": 0}


class CommitMismatch(VortexError):
    code = "commit_mismatch"


@dataclass
class Plan:
    commit: str
    mixins: str
    mods: list[dict]            # {id, version, sha256, path}
    key: str
    version: str
    case: str                   # up_to_date | rebuild | first
    hooks: int = 0
    crates: bool = False
    estimate: dict = field(default_factory=dict)
    profile: str = "performance"
    strategy: str = ""          # "" | newest | base, see horizon_profiles
    isolate: bool = False
    foreign: list[dict] = field(default_factory=list)   # {id, commit}: mods built on a commit other than their own pin

    def tag(self) -> str:
        """How the build was asked for. Part of the trust fingerprint: asking differently needs a new yes."""
        return f"{self.profile}|{self.strategy}|{int(self.isolate)}"


def groups(mods: list[Native]) -> dict[str, list[str]]:
    """Pinning mods by the commit they pin. Mods with `hooks` follow the others."""
    found: dict[str, list[str]] = {}
    for m in mods:
        if m.hooks is None:
            found.setdefault(m.horizon, []).append(m.id)
    return found


def mismatch_details(found: dict[str, list[str]]) -> list[dict]:
    return [{"commit": commit[:7], "mods": sorted(ids)} for commit, ids in sorted(found.items())]


def resolve_commit(mods: list[Native], base_commit: Callable[[], str], strategy: str = "", date_of: Callable[[str], str] | None = None, pick: str = "") -> str:
    """The one commit this set builds on. Pins that disagree raise CommitMismatch naming every mod and commit, unless the
    player chose to try anyway: `newest` takes the latest-committed pin, `base` the Horizon the instance sits on."""
    if strategy == "base":
        return base_commit()
    found = groups(mods)
    if strategy == "pin":
        chosen = [c for c in found if pick and c.startswith(pick)]
        if len(chosen) != 1:
            raise VortexError("That commit is not one the mods pin")
        return chosen[0]
    if len(found) > 1:
        if strategy == "newest" and date_of:
            return max(found, key=lambda c: (date_of(c), c))
        names = "; ".join(f"{', '.join(g['mods'])} ({g['commit']})" for g in mismatch_details(found))
        raise CommitMismatch(f"These mods were made for different Horizon commits: {names}. Turn off all but one group, or try building anyway.",
                             details={"groups": mismatch_details(found)})
    return next(iter(found)) if found else base_commit()


def foreign_mods(mods: list[Native], commit: str) -> list[dict]:
    """Mods that will be built on a commit that is not the one they were made for. Hook-point mods never pin, so never."""
    return [{"id": m.id, "commit": m.horizon[:7]} for m in mods if m.hooks is None and m.horizon != commit]


def resolve_mixins(mods: list[Native], committed: Callable[[str], str]) -> str:
    """The newest horizon-mixins the mods name: it stays compatible forward, so one tool applies them all."""
    named = sorted({m.mixins for m in mods})
    if not named:
        return MIXINS_DEFAULT
    return named[0] if len(named) == 1 else max(named, key=lambda r: (committed(r), r))


def cache_key(commit: str, mixins: str, rust: str, profile: str, mods: list[tuple[str, str]]) -> str:
    """Same commit, tool, Rust, profile and mod bytes means the same game. Mod order does not matter here: the mixin
    tool orders hooks itself by priority and id."""
    data = json.dumps({"commit": commit, "mixins": mixins, "rust": rust, "profile": profile, "mods": sorted(mods)}, sort_keys=True)
    return hashlib.sha256(data.encode("utf-8")).hexdigest()[:12]


def version_name(commit: str, key: str) -> str:
    return f"{PREFIX}{commit[:7]}-{key}"


def hooks_in(text: str) -> int | None:
    found = HOOKS_LINE.search(text)
    return int(found[1]) if found else None


def estimate(case: str, *, windows: bool = False, have_rust: bool = False, have_target: bool = False, free: int = 0) -> dict:
    base = {"up_to_date": UP_TO_DATE, "rebuild": REBUILD, "first": FIRST_BUILD}[case]
    need = base["bytes"]
    if case == "first" and have_target:
        need = REBUILD["bytes"]
    elif case == "first" and windows and not have_rust:
        need += WINDOWS_TOOLS
    minutes = base["minutes"] if not (case == "first" and have_target) else (3, 10)
    return {"minutes_low": minutes[0], "minutes_high": minutes[1], "bytes": need, "free_bytes": free}


def read_record(version_dir: Path) -> dict | None:
    data = read_json(version_dir / RECORD)
    return data if isinstance(data, dict) and (version_dir / ".installed").is_file() else None


def record_matches(record: dict | None, mods: list[tuple[str, str]]) -> bool:
    """A built game is current only for exactly these mods, by file hash. Never by what a note in the instance says.
    A mod the build left out counts as covered: it is not in the game, and the record says so."""
    if not record or not isinstance(record.get("mods"), list):
        return False
    left = record.get("left_out") if isinstance(record.get("left_out"), list) else []
    built = sorted((str(m.get("id")), str(m.get("sha256"))) for m in [*record["mods"], *left] if isinstance(m, dict))
    return built == sorted(mods)


def registry_packages(lock_text: str) -> set[tuple[str, str, str, str]]:
    """Downloaded packages of a Cargo.lock; workspace members have no source."""
    import tomllib
    try:
        data = tomllib.loads(lock_text)
    except ValueError as e:
        raise VortexError(f"Cargo.lock is not readable: {e}") from e
    return {(str(p.get("name")), str(p.get("version")), str(p.get("source")), str(p.get("checksum")))
            for p in data.get("package", []) if isinstance(p, dict) and p.get("source")}


def locked_crates_only(source_lock: str, stage_lock: str) -> list[str]:
    """Horizon's own Cargo.lock is the allow list: a mod's crate may not bring a package the game does not already ship."""
    extra = registry_packages(stage_lock) - registry_packages(source_lock)
    return sorted(f"{name} {version}" for name, version, _, _ in extra)
