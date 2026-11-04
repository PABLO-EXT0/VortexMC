"""A mod that declares it is only for servers does nothing in this launcher's game (per-jar, cached)."""
from __future__ import annotations

from .base import Ctx, Mod, finding, disable


def check_mod(mod: Mod, mc: str, loader: str, loader_version: str, accepted: list[str]) -> list[dict]:
    meta = mod.meta(accepted) if mod.variants else None
    if meta and meta.get("side") == "server":
        return [{"rule_id": "sides_server_only", "severity": "amber", "title": f"{mod.title} is for servers only",
                 "detail": "The mod declares it runs on dedicated servers only, so it does nothing in the game you play here.",
                 "fix": "disable", "evidence": "declared"}]
    return []


def run(ctx: Ctx) -> list[dict]:
    out = []
    for mod in ctx.enabled:
        for raw in ctx.per_mod.get(mod.path, []):
            if raw["rule_id"] == "sides_server_only":
                out.append(finding(raw["rule_id"], raw["severity"], raw["title"], raw["detail"], mods=[mod],
                                   evidence=raw["evidence"], fixes=[disable(mod)]))
    return out
