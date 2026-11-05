"""One small module per rule; each exposes `run(ctx) -> [finding]`. Rules that look at a single jar also expose
`check_mod`, whose results the engine caches per file hash."""
from __future__ import annotations

import logging

from . import conflicts, crashes, deps, duplicates, files, horizon, horizon_mods, java, jvmargs, mcloader, mixed, ram, sides
from .base import RANK, Ctx, Mod, finding

log = logging.getLogger(__name__)

RULES = (files, mcloader, sides, deps, duplicates, conflicts, mixed, java, ram, jvmargs, crashes)
HORIZON_RULES = (horizon, horizon_mods, crashes)
PER_MOD = (mcloader, sides)
RULES_VERSION = "1"   # bump when a per-jar rule changes, so cached answers are not reused


def per_mod_check(mod: Mod, mc: str, loader: str, loader_version: str, accepted: list[str]) -> list[dict]:
    out: list[dict] = []
    for rule in PER_MOD:
        out.extend(rule.check_mod(mod, mc, loader, loader_version, accepted))
    return out


def run_all(ctx: Ctx) -> list[dict]:
    """Every finding, worst first. A rule that fails is logged and skipped: one bad rule never hides the others."""
    found: list[dict] = []
    for rule in HORIZON_RULES if ctx.horizon else RULES:
        try:
            found.extend(rule.run(ctx))
        except Exception:
            log.exception("Health rule %s failed", rule.__name__)
    seen: set[str] = set()
    unique = [f for f in found if not (f["id"] in seen or seen.add(f["id"]))]
    unique.sort(key=lambda f: (RANK[f["severity"]], f["rule_id"], f["title"]))
    return unique


__all__ = ["RULES", "RULES_VERSION", "Ctx", "Mod", "finding", "per_mod_check", "run_all"]
