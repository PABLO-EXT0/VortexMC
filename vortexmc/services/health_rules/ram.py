"""Memory against what the instance and the computer can give. All of it is a judgement, so all of it is heuristic."""
from __future__ import annotations

from ..health_ranges import parse
from .base import Ctx, finding

STEP = 512


def recommend_memory(mc: str, mod_count: int, system_mb: int | None) -> int:
    """A sensible -Xmx in MB: more for newer versions and bigger mod lists, never above 75% of the computer's RAM."""
    v = parse(mc)
    modern = bool(v and (v[0][0] >= 26 or (v[0][0] == 1 and len(v[0]) > 1 and v[0][1] >= 17)))
    want = (2048 if modern else 1536) + 35 * mod_count
    want = min(max(want, 2048), 8192)
    if system_mb:
        want = min(want, int(system_mb * 0.75))
    return max(1024, -(-want // STEP) * STEP)


def run(ctx: Ctx) -> list[dict]:
    mem = ctx.instance.get("memory_mb", 4096)
    count = len([m for m in ctx.enabled if not m.error])
    out = []
    rec = recommend_memory(ctx.mc, count, ctx.system_mb)
    if mem < rec * 0.65 and mem < rec - STEP:
        out.append(finding("ram_low", "amber", f"{mem} MB of memory is low for {count} mod{'s' if count != 1 else ''}" if count else
                           f"{mem} MB of memory is low for Minecraft {ctx.mc}",
                           f"About {rec} MB is a safer start for this setup. Too little memory causes stutter and out-of-memory crashes.",
                           evidence="heuristic", fixes=[{"type": "set_memory", "label": f"Use {rec} MB", "mb": rec}]))
    if ctx.system_mb and mem > ctx.system_mb * 0.85:
        safe = max(2048, int(ctx.system_mb * 0.6) // STEP * STEP)
        out.append(finding("ram_high", "amber", f"{mem} MB is more than this computer comfortably has",
                           f"This computer has about {ctx.system_mb} MB. Giving the game almost all of it makes everything slow.",
                           evidence="heuristic", fixes=[{"type": "set_memory", "label": f"Use {safe} MB", "mb": safe}]))
    return out
