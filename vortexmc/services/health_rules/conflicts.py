"""Mods that declare they do not work together: Fabric/Quilt breaks and conflicts, Forge/NeoForge incompatible and
discouraged, and Modrinth's own "incompatible" dependencies (read from the cache the background scan fills)."""
from __future__ import annotations

from ..health_ranges import matches, show
from .base import Ctx, Mod, disable, finding

PLATFORM_IDS = {"minecraft", "java"}


def _pair(rule: str, severity: str, a: Mod, b: Mod, detail: str, evidence: str = "declared") -> dict:
    return finding(rule, severity, f"{a.title} does not work with {b.title}", detail, mods=[a, b], evidence=evidence,
                   fixes=[disable(a), disable(b)])


def run(ctx: Ctx) -> list[dict]:
    out: dict[str, dict] = {}
    for a in ctx.enabled:
        meta = a.meta(ctx.accepted)
        if not meta or a.error or meta["loader"] not in ctx.accepted:
            continue
        for bad in meta.get("incompat", []):
            if bad["id"] in PLATFORM_IDS or bad["id"] in ("fabricloader", "fabric-loader", "quilt_loader", "quilt-loader", "forge", "neoforge"):
                continue   # against the game or the loader: handled with the per-jar rules
            for b in ctx.enabled:
                bm = b.meta(ctx.accepted)
                if b is a or not bm or bad["id"] not in bm["ids"]:
                    continue
                if bad["range"] != "*":   # a range can only be judged against the mod's own version
                    if bad["id"] != bm["id"] or matches(meta["loader"], bad["range"], bm["version"]) is not True:
                        continue
                hard = bad["hard"]
                span = "" if bad["range"] == "*" else f" {show(bad['range'])}"
                verb = "breaks" if hard else "may conflict with"
                pair = _pair("declared_conflict", "red" if hard else "amber", a, b,
                             f"{a.title} declares that it {verb} {b.title}{span}.")
                out.setdefault(pair["id"], pair)
    by_project = {m.entry.get("project_id"): m for m in ctx.enabled if m.entry.get("project_id")}
    for a in ctx.enabled:
        for pid in ctx.remote.get(a.entry.get("version_id", ""), []):
            b = by_project.get(pid)
            if b is not None and b is not a:
                pair = _pair("modrinth_incompatible", "red", a, b,
                             f"Modrinth lists {b.title} as incompatible with this version of {a.title}.")
                out.setdefault(pair["id"], pair)
    return list(out.values())
