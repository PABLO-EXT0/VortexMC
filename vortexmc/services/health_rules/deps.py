"""Required dependencies that are missing, turned off or the wrong version. Declared by the mods themselves."""
from __future__ import annotations

from ..modmeta import PLATFORM
from ..health_ranges import matches, show
from .base import Ctx, Mod, enable, finding

# Quilted Fabric API stands in for Fabric API.
ALIASES = {"quilted_fabric_api": ("fabric-api", "fabric")}


def _provided(mods: list[Mod], accepted: list[str]) -> dict[str, list[tuple[Mod, bool]]]:
    """mod id -> [(mod, is that mod's own id)]. Everything a mod bundles or `provides` counts as present."""
    out: dict[str, list[tuple[Mod, bool]]] = {}
    for m in mods:
        meta = m.meta(accepted)
        if not meta or m.error:
            continue
        for mid in [*meta["ids"], *ALIASES.get(meta["id"], ())]:
            out.setdefault(mid, []).append((m, mid == meta["id"]))
    return out


def run(ctx: Ctx) -> list[dict]:
    have = _provided(ctx.enabled, ctx.accepted)
    off = _provided([m for m in ctx.mods if not m.enabled], ctx.accepted)
    missing: dict[str, list[tuple[Mod, dict]]] = {}
    wrong: dict[tuple[str, str], tuple[Mod, Mod, dict]] = {}
    for mod in ctx.enabled:
        meta = mod.meta(ctx.accepted)
        if not meta or meta["loader"] not in ctx.accepted:
            continue
        for need in meta.get("needs", []):
            mid = need["id"]
            if mid in PLATFORM or mid == "java":
                continue
            if mid not in have:
                missing.setdefault(mid, []).append((mod, need))
                continue
            owners = [(p, own) for p, own in have[mid] if own and p.meta(ctx.accepted)["version"]]
            if owners and not any(matches(meta["loader"], need["range"], p.meta(ctx.accepted)["version"]) in (True, None)
                                  for p, _ in owners):
                wrong[(mod.path, mid)] = (mod, owners[0][0], need)
    out = []
    for mid, users in missing.items():
        mods = [m for m, _ in users]
        names = ", ".join(m.title for m in mods[:3]) + ("…" if len(mods) > 3 else "")
        detail = f"{names} {'needs' if len(mods) == 1 else 'need'} the mod \"{mid}\" and it is not installed."
        fixes = [{"type": "find", "label": f"Find {mid}", "query": mid}]
        if mid in off:
            provider = off[mid][0][0]
            detail = f"{names} {'needs' if len(mods) == 1 else 'need'} {provider.title}, which is turned off."
            fixes = [enable(provider)]
        out.append(finding("missing_dependency", "red", f"Missing dependency: {mid}", detail, mods=mods, key=mid, fixes=fixes))
    for (path, mid), (mod, provider, need) in wrong.items():
        pmeta = provider.meta(ctx.accepted)
        fixes = [{"type": "update", "label": f"Update {provider.title}", "path": provider.path}] if provider.entry.get("project_id") \
            else [{"type": "find", "label": f"Find {mid}", "query": mid}]
        out.append(finding("dependency_version", "red", f"{mod.title} needs {mid} {show(need['range'])}",
                           f"{provider.title} {pmeta['version']} is installed, which is outside the range {show(need['range'])} "
                           f"that {mod.title} declares.", mods=[mod, provider], key=mid, fixes=fixes))
    return out
