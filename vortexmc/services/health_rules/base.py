"""What every rule receives (`Ctx`, `Mod`) and the one way a finding is built.

A finding: {id, severity red|amber|blue, rule_id, title, detail, mods_involved [{path, title}],
            evidence "declared"|"heuristic", fixes [{type, label, ...}]}
  declared   a mod's own metadata, Mojang's version JSON or a documented rule says so
  heuristic  our own judgement from numbers or patterns; may be wrong
Red = will not launch, amber = likely problem, blue = tip.
"""
from __future__ import annotations

import hashlib
from dataclasses import dataclass, field
from typing import Any

from ..content_types import LOADER_PREF
from ..modmeta import pick

RANK = {"red": 0, "amber": 1, "blue": 2}
LOADER_NAME = {"fabric": "Fabric", "quilt": "Quilt", "forge": "Forge", "neoforge": "NeoForge"}


@dataclass
class Mod:
    path: str                 # "mods/x.jar", always the turned-on name
    file: str
    enabled: bool
    size: int
    mtime: float
    sha1: str
    variants: dict            # loader -> metadata (modmeta)
    error: str | None
    entry: dict = field(default_factory=dict)   # what VortexMC recorded when it installed this file

    def meta(self, accepted: list[str]) -> dict | None:
        return pick(self.variants, accepted) if self.variants else None

    @property
    def title(self) -> str:
        m = next(iter(self.variants.values()), None) or {}
        return m.get("name") or self.entry.get("title") or self.file.removesuffix(".disabled").removesuffix(".jar")


@dataclass
class Ctx:
    instance: dict
    game_dir: Any
    mc: str
    loader: str
    loader_version: str
    mods: list[Mod]
    version_meta: dict | None = None
    java_required: int | None = None       # what Mojang's version JSON (or the fallback table) asks for
    java_info: dict | None = None          # the instance's own Java, probed; None = VortexMC picks one
    java_failed: bool = False              # a Java path is set and does not run
    system_mb: int | None = None
    crashes: list[dict] = field(default_factory=list)
    remote: dict = field(default_factory=dict)      # Modrinth version id -> project ids it declares incompatible
    files: dict | None = None              # repair.local_state
    per_mod: dict = field(default_factory=dict)     # path -> cached per-jar findings (mcloader, sides)
    native_mods: list = field(default_factory=list)  # Horizon: (file, Native, sha256) of each native mod turned on
    native_error: str = ""                           # Horizon: a turned-on native mod that cannot be read
    horizon_facts: dict = field(default_factory=dict)  # Horizon: {rows, status, requires} from `HorizonFacts`

    @property
    def accepted(self) -> list[str]:
        return LOADER_PREF.get(self.loader, [])

    @property
    def enabled(self) -> list[Mod]:
        return [m for m in self.mods if m.enabled]

    @property
    def horizon(self) -> bool:
        return self.instance.get("type") == "horizon"

    @property
    def java_major(self) -> int | None:
        """The Java the game will run with: the instance's own, else the one Mojang asks for."""
        return self.java_info["major"] if self.java_info else self.java_required


def loader_name(loader: str) -> str:
    return LOADER_NAME.get(loader, loader.title() or "vanilla")


def finding(rule_id: str, severity: str, title: str, detail: str, *, mods: list[Mod] | tuple = (), evidence: str = "declared",
            fixes: list[dict] | None = None, key: str = "") -> dict:
    """The id is stable for the same rule, mods and `key`, so an ignore survives a re-check."""
    paths = sorted(m.path for m in mods)
    digest = hashlib.sha1(f"{rule_id}|{key}|{','.join(paths)}".encode()).hexdigest()[:12]
    return {"id": digest, "severity": severity, "rule_id": rule_id, "title": title, "detail": detail,
            "mods_involved": [{"path": m.path, "title": m.title} for m in mods][:12], "evidence": evidence,
            "fixes": fixes or []}


def disable(*mods: Mod, label: str = "") -> dict:
    names = ", ".join(m.title for m in mods)
    return {"type": "disable", "label": label or (f"Turn off {names}" if len(names) < 40 else f"Turn off {len(mods)} mods"),
            "paths": [m.path for m in mods]}


def enable(*mods: Mod) -> dict:
    return {"type": "enable", "label": f"Turn on {', '.join(m.title for m in mods)}"[:60], "paths": [m.path for m in mods]}
