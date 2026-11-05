"""The instance's own JVM arguments: ones that would stop the game, and ones that run code. Imported packs can set them."""
from __future__ import annotations

import re

from ...core.errors import ValidationError
from ...core.security import risky_jvm_args
from ..instances import split_args
from .base import Ctx, finding

GC = re.compile(r"^-XX:\+Use(G1|Z|Shenandoah|Parallel|Serial|ConcMarkSweep)GC\Z")
SIZE = re.compile(r"^-Xm[sx](\d+)([kKmMgG]?)\Z")
UNIT = {"": 1 / (1024 * 1024), "k": 1 / 1024, "m": 1, "g": 1024}
TAKES_VALUE = {"-cp", "-classpath", "--class-path", "--add-modules", "--add-opens", "--add-exports", "--add-reads",
               "--module-path", "-p", "--limit-modules", "--patch-module", "--upgrade-module-path"}


def _mb(arg: str) -> float | None:
    m = SIZE.match(arg)
    return int(m.group(1)) * UNIT[m.group(2).lower()] if m else None


def _remove(args: list[str]) -> dict | None:
    return {"type": "remove_jvm_args", "label": "Remove " + ("it" if len(args) == 1 else f"these {len(args)}"), "tokens": args}


def run(ctx: Ctx) -> list[dict]:
    text = ctx.instance.get("jvm_args", "")
    if not text.strip():
        return []
    try:
        args = split_args(text)
    except ValidationError as e:
        return [finding("jvm_invalid", "red", "The JVM arguments cannot be read", e.message, fixes=[])]
    out = []
    # a word without a dash is not an option: Java would take it for the program to run (unless it is an option's value)
    values = {args[i + 1] for i, a in enumerate(args[:-1]) if a in TAKES_VALUE}
    stray = [a for a in args if not a.startswith(("-", "@")) and a not in values]
    if stray:
        out.append(finding("jvm_stray", "red", f"\"{stray[0][:40]}\" in the JVM arguments is not an option",
                           "Java treats the first word without a dash as the program to run, so the game cannot start. Options start with a dash, like -Xmx4G.",
                           key=",".join(stray), fixes=[_remove(stray)]))
    if "-jar" in args:
        out.append(finding("jvm_jar", "red", "-jar in the JVM arguments stops the game from starting",
                           "VortexMC starts the game by its class path; -jar replaces that.", key="jar", fixes=[_remove(["-jar"])]))
    gcs = [a for a in args if GC.match(a)]
    if len({GC.match(a).group(1) for a in gcs}) > 1:
        out.append(finding("jvm_gc", "red", "Two garbage collectors are selected",
                           "Java refuses to start when more than one -XX:+Use...GC option is given.", key="gc", fixes=[_remove(gcs[1:])]))
    xms, xmx = next((a for a in args if a.startswith("-Xms")), None), next((a for a in args if a.startswith("-Xmx")), None)
    if xms and _mb(xms) and _mb(xms) > ctx.instance.get("memory_mb", 4096):
        out.append(finding("jvm_xms", "red", "-Xms is larger than the memory limit",
                           f"{xms} is above the instance's memory ({ctx.instance.get('memory_mb', 4096)} MB), and Java refuses to start.",
                           key="xms", fixes=[_remove([xms])]))
    if xmx:
        out.append(finding("jvm_xmx", "blue", "-Xmx in the JVM arguments is ignored",
                           "VortexMC uses the Memory setting for the maximum heap, so this option has no effect.", key="xmx",
                           evidence="declared", fixes=[_remove([xmx])]))
    cms = [a for a in args if a == "-XX:+UseConcMarkSweepGC"]
    if cms and ctx.java_major and ctx.java_major >= 14:
        out.append(finding("jvm_cms", "amber", "The CMS garbage collector was removed from Java 14 and later",
                           f"Java {ctx.java_major} ignores or rejects this option.", evidence="heuristic", key="cms", fixes=[_remove(cms)]))
    risky = risky_jvm_args(args)
    for level in ("red", "amber"):
        hits = [r for r in risky if r["level"] == level]
        if hits:
            names = "; ".join(f"{r['arg']} ({r['reason']})" for r in hits[:4])
            out.append(finding("jvm_risky", level, f"{len(hits)} JVM argument{'s' if len(hits) != 1 else ''} run code or change security",
                               f"Check these are yours: {names}. Imported packs can add them.", evidence="heuristic",
                               key=level, fixes=[_remove([r["arg"] for r in hits])]))
    return out
