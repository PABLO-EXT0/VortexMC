"""Java against what Minecraft and the mods need. Mojang's version JSON states the major version; the table below
is only the fallback for a version JSON without it."""
from __future__ import annotations

from ..health_ranges import is_release, matches, parse, show
from .base import Ctx, finding


def required_java(mc: str, meta: dict | None = None) -> int | None:
    """The Java major version Minecraft `mc` asks for. Version JSON first, then a table; None if unsure (snapshots)."""
    stated = ((meta or {}).get("javaVersion") or {}).get("majorVersion")
    if isinstance(stated, int) and 6 <= stated <= 99:
        return stated
    v = parse(mc)
    if v is None or v[1]:
        return None
    nums = v[0]
    if nums[0] >= 26:                       # year-based versions: 26.1 is the first to need Java 25
        return 25
    if nums[0] != 1:
        return None
    minor, patch = nums[1] if len(nums) > 1 else 0, nums[2] if len(nums) > 2 else 0
    if minor <= 16:
        return 8
    if minor == 17:
        return 16
    if minor < 20 or (minor == 20 and patch < 5):
        return 17
    return 21


def run(ctx: Ctx) -> list[dict]:
    out = []
    need, mine = ctx.java_required, ctx.java_info
    clear = {"type": "clear_java", "label": "Let VortexMC choose the Java"}
    if ctx.java_failed:
        return [finding("java_broken", "red", "The Java set for this instance does not run",
                        f"VortexMC tried to start {ctx.instance.get('java_path', '')[:120]} and it failed.", fixes=[clear])]
    if mine and need and mine["major"] < need:
        out.append(finding("java_old", "red", f"Java {mine['major']} is too old: Minecraft {ctx.mc} needs Java {need}",
                           f"The version's own data asks for Java {need} or newer; this instance is set to Java {mine['major']}.",
                           fixes=[{"type": "set_java", "label": f"Use Java {need}", "major": need}, clear]))
    elif mine and need and need <= 8 < mine["major"]:
        out.append(finding("java_new", "amber", f"Java {mine['major']} may be too new for Minecraft {ctx.mc}",
                           f"Versions that ask for Java {need} often fail to start on newer Java, especially with Forge.",
                           evidence="heuristic", fixes=[{"type": "set_java", "label": f"Use Java {need}", "major": need}, clear]))
    if mine and mine.get("arch") == "x86":
        mem = ctx.instance.get("memory_mb", 4096)
        out.append(finding("java_32bit", "red" if mem > 1536 else "amber", "This Java is 32-bit",
                           "32-bit Java cannot use more than about 1.5 GB of memory" + (f", and this instance asks for {mem} MB." if mem > 1536 else "."),
                           evidence="heuristic", fixes=[clear]))
    if ctx.java_major:
        for mod in ctx.enabled:
            meta = mod.meta(ctx.accepted)
            for n in (meta or {}).get("needs", []) if meta and meta["loader"] in ("fabric", "quilt") else []:
                if n["id"] == "java" and matches(meta["loader"], n["range"], str(ctx.java_major)) is False:
                    fit = next((m for m in range(max(ctx.java_major, 8), 31) if matches(meta["loader"], n["range"], str(m))), None)
                    out.append(finding("java_mod", "red", f"{mod.title} needs Java {show(n['range'])}, this instance uses Java {ctx.java_major}",
                                       f"The mod declares it needs Java {show(n['range'])}.", mods=[mod], key="java",
                                       fixes=[{"type": "set_java", "label": f"Use Java {fit}", "major": fit}] if fit else []))
    return out
