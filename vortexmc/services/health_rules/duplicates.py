"""The same mod installed twice (two versions, or two copies). Fabric, Quilt and Forge stop on a duplicate mod id."""
from __future__ import annotations

from ..health_ranges import compare, parse
from .base import Ctx, Mod, disable, finding


def _newest_first(mods: list[Mod], accepted: list[str]) -> list[Mod]:
    def key(m: Mod):
        v = parse(m.meta(accepted)["version"])
        return (v is not None, v[0] if v else (), m.mtime)
    return sorted(mods, key=key, reverse=True)


def run(ctx: Ctx) -> list[dict]:
    groups: dict[str, list[Mod]] = {}
    for mod in ctx.enabled:
        meta = mod.meta(ctx.accepted)
        if meta and not mod.error:
            groups.setdefault(meta["id"], []).append(mod)
    out = []
    for mid, group in groups.items():
        if len(group) < 2:
            continue
        ordered = _newest_first(group, ctx.accepted)
        names = " and ".join(f"{m.title} {m.meta(ctx.accepted)['version']}".strip() for m in ordered[:3])
        same = len({m.sha1 for m in group}) == 1
        why = "These are identical files." if same else "They are different versions of one mod."
        fixes = [disable(m, label=f"Turn off {m.file}"[:60]) for m in reversed(ordered[1:])][:3]
        out.append(finding("duplicate", "red", f"{names} are the same mod",
                           f"Both use the mod id \"{mid}\". {why} The loader refuses to start with the same id twice.",
                           mods=group, key=mid, fixes=fixes))
    return out
