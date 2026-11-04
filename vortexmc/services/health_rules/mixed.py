"""Mods for several loaders in one mods folder: the instance can only run one of them."""
from __future__ import annotations

from .base import Ctx, Mod, disable, finding, loader_name


def run(ctx: Ctx) -> list[dict]:
    if not ctx.loader:
        return []
    mine, foreign = [], {}
    for mod in ctx.enabled:
        if mod.error or not mod.variants:
            continue
        if set(mod.variants) & set(ctx.accepted):
            mine.append(mod)
        else:
            foreign.setdefault(sorted(mod.variants)[0], []).append(mod)
    if not foreign:
        return []
    families = {ctx.loader, *foreign}
    if len(families) < 2 or not (mine or len(foreign) > 1):
        return []
    biggest = max(foreign, key=lambda k: len(foreign[k]))
    other = [m for group in foreign.values() for m in group]
    names = ", ".join(loader_name(x) for x in sorted(families))
    fixes = [disable(*other, label=f"Turn off {len(other)} mod{'s' if len(other) != 1 else ''} for other loaders")]
    if len(foreign[biggest]) > len(mine):
        fixes.append({"type": "switch_loader", "label": f"Switch this instance to {loader_name(biggest)}", "loader": biggest})
    return [finding("mixed_loaders", "red", f"Mods for different loaders are mixed ({names})",
                    f"{len(mine)} mod{'s' if len(mine) != 1 else ''} fit {loader_name(ctx.loader)}; "
                    f"{len(other)} are built only for {', '.join(loader_name(x) for x in sorted(foreign))}.",
                    mods=other[:8], key="mixed", fixes=fixes)]
