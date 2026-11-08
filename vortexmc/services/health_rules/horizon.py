"""Horizon instances run a native game, not Java: Java mods do nothing there, and native mods must agree on one commit."""
from __future__ import annotations

from ..horizon_build import groups, mismatch_details
from .base import Ctx, finding


def run(ctx: Ctx) -> list[dict]:
    if not ctx.horizon:
        return []
    found = []
    jars = [m for m in ctx.mods if not m.error or m.file.endswith(".jar")]
    if jars:
        found.append(finding("horizon_java_mods", "amber", f"{len(jars)} Java mod file{'s' if len(jars) != 1 else ''} in a Horizon instance",
                             "Horizon cannot load Fabric, Quilt, Forge or NeoForge mods. Horizon's own mods go on the Mods tab.",
                             mods=jars[:6], evidence="heuristic"))
    if ctx.native_error:
        found.append(finding("horizon_native_unreadable", "red", "A native mod cannot be read", ctx.native_error, evidence="declared"))
    pinned = groups([native for _, native, _ in ctx.native_mods])
    if len(pinned) > 1 and ctx.horizon_facts.get("status", {}).get("state") != "up_to_date":
        text = "; ".join(f"{', '.join(g['mods'])} ({g['commit']})" for g in mismatch_details(pinned))
        ranked = sorted(pinned.items(), key=lambda p: (-len(p[1]), p[0]))
        others = sorted(m for _, ids in ranked[1:] for m in ids)
        rows = {r["id"]: r["file"] for r in ctx.horizon_facts.get("rows", [])}
        fixes = [{"type": "horizon_off", "label": f"Keep {ranked[0][1][0]}, turn off {len(others)} other{'s' if len(others) != 1 else ''}", "files": [rows[m] for m in others if m in rows]}] if all(m in rows for m in others) else []
        found.append(finding("horizon_native_commits", "red", "These native mods cannot build together",
                             f"Every native mod must pin the same Horizon commit: {text}. Turn off all but one group on the Mods tab, or try building anyway there: it may work, but nobody has tested the mix.", evidence="declared", fixes=fixes))
    return found
