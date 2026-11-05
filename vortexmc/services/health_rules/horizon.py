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
    if len(pinned) > 1:
        text = "; ".join(f"{', '.join(g['mods'])} ({g['commit']})" for g in mismatch_details(pinned))
        found.append(finding("horizon_native_commits", "red", "These native mods cannot build together",
                             f"Every native mod must pin the same Horizon commit: {text}. Turn off all but one group on the Mods tab.", evidence="declared"))
    return found
