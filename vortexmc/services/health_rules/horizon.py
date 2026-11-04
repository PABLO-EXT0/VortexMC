"""Horizon instances run a native game, not Java. Java mods placed in an instance do nothing there."""
from __future__ import annotations

from .base import Ctx, finding


def run(ctx: Ctx) -> list[dict]:
    jars = [m for m in ctx.mods if not m.error or m.file.endswith(".jar")]
    if not ctx.horizon or not jars:
        return []
    return [finding("horizon_java_mods", "amber", f"{len(jars)} Java mod file{'s' if len(jars) != 1 else ''} in a Horizon instance",
                    "Horizon cannot load Fabric, Quilt, Forge or NeoForge mods. Horizon's own mods (.hmod) go in its horizon-mods folder. "
                    "Native (.hnmod) mod checks arrive with native-mod support.", mods=jars[:6], evidence="heuristic")]
