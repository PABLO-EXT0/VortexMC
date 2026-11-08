"""What a native build can be asked to do: its profile, and whether to try mods that were made for another Horizon.

Pure: no tool runs here. Everything a page may choose is a name from a short list, never a flag, a path or a commit.

Profiles are Horizon's own (docs/native-mods.md, launcher/src/native_mods.rs, read 2026-11-08):
  performance  Cargo profile `fast` as the workspace defines it. The everyday build.
  dev          `fast` with the game crate's opt-level lowered to 0: a mod edit rebuilds much sooner, the game runs slower.
  release      Cargo profile `release`: slowest to build, a little faster to play.
A Horizon revision with no `[profile.fast]` has only `release`, so every choice builds that.

Strategies, for when the mods do not agree on one commit (VortexMC's default is still to refuse and say why):
  ""        one commit or none: build as before. Mods pinned to different commits stop the review.
  "newest"  build every mod on the most recently committed commit any of them pins.
  "base"    build every mod on the Horizon the instance sits on, pinned or not.
  "pin"     build every mod on the commit one group of mods pins (`commit`, 7 to 40 hex, must be one of the pins). Needs no network
            lookup, so it still works when GitHub's API is down.
Both are untested combinations, so the trust dialog says so, and `isolate` leaves out a mod that stops the build and tries again.
"""
from __future__ import annotations

import re
from dataclasses import dataclass

from ..core.errors import ValidationError

PROFILES = ("performance", "dev", "release")
DEFAULT_PROFILE = "performance"
STRATEGIES = ("", "newest", "base", "pin")
HEX = re.compile(r"^[0-9a-f]{7,40}\Z")
DEV_OPT = "profile.fast.package.horizon-client.opt-level=0"
LEGACY = {"fast": "performance"}       # records written before profiles had names
MAX_TRIES = 3                          # one build, then at most two without the mods that stopped it
OTHER_VERSION, STOPPED = "other_version", "stopped"


def clean_profile(value: object) -> str:
    """A profile id, or "" when it is not one. Old records name the Cargo profile, so `fast` reads as performance."""
    if isinstance(value, str):
        value = LEGACY.get(value, value)
        if value in PROFILES:
            return value
    return ""


def cargo_for(profile: str, has_fast: bool) -> tuple[str, list[str]]:
    """(the Cargo profile folder, extra `--config` arguments). Fixed strings only."""
    if not has_fast or profile == "release":
        return "release", []
    if profile == "dev":
        return "fast", ["--config", DEV_OPT]
    return "fast", []


@dataclass(frozen=True)
class Options:
    profile: str = ""          # "" = the instance's saved choice
    strategy: str = ""
    isolate: bool = False
    commit: str = ""           # only with strategy "pin"

    @classmethod
    def read(cls, data: object) -> "Options":
        """From the bridge. Unknown keys or values are refused, not ignored."""
        if data is None:
            return cls()
        if not isinstance(data, dict) or set(data) - {"profile", "strategy", "isolate", "commit"}:
            raise ValidationError("Build options are a profile, a strategy and whether to leave out mods that stop the build")
        profile = data.get("profile", "")
        if profile != "" and profile not in PROFILES:
            raise ValidationError(f"Unknown build profile. Use one of: {', '.join(PROFILES)}")
        strategy = data.get("strategy", "")
        if strategy not in STRATEGIES:
            raise ValidationError("Unknown strategy for mods made for other Horizon versions")
        isolate = data.get("isolate", False)
        if not isinstance(isolate, bool):
            raise ValidationError("isolate must be true or false")
        commit = data.get("commit", "")
        if strategy == "pin":
            if not isinstance(commit, str) or not HEX.match(commit):
                raise ValidationError("Name the commit to build on (7 to 40 hex characters)")
        elif commit != "":
            raise ValidationError("A commit goes only with the pin strategy")
        return cls(profile, strategy, isolate, commit)

    def with_profile(self, saved: str) -> "Options":
        return Options(self.profile or clean_profile(saved) or DEFAULT_PROFILE, self.strategy, self.isolate, self.commit)


def _named(text: str, mod_id: str) -> bool:
    """Does a failure name this mod by where its files sit while building (`incoming/<id>/`, `mixins/<id>/`)? A bare word
    would match game source that happens to share a name, so only those paths count."""
    return re.search(rf"(?:incoming|mixins|mods)[/\\]{re.escape(mod_id)}(?:[/\\]|(?![A-Za-z0-9_]))", text) is not None


def culprits(text: str, mods: list[dict], foreign: set[str]) -> list[dict]:
    """Which mods to leave out after a failed build: [{id, reason}]. Mods the failure names by path first; with none named,
    the ones built on a commit other than their own. Never every mod: a game with nothing in it is not a modded game.
    The wording of the real tools' errors is not known to be stable, so this is a heuristic and the result is always shown."""
    ids = [m["id"] for m in mods]
    named = [i for i in ids if _named(text, i)]
    chosen = [(i, OTHER_VERSION if i in foreign else STOPPED) for i in named]
    if not chosen:
        chosen = [(i, OTHER_VERSION) for i in ids if i in foreign]
    if len(chosen) >= len(ids):
        return []
    return [{"id": i, "reason": r} for i, r in chosen]
