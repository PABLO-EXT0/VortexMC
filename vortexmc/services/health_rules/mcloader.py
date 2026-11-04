"""Per-jar rules that depend only on the jar, the Minecraft version and the loader (so they are cached per file hash):
a mod built for another loader or Minecraft version, or needing a newer loader build."""
from __future__ import annotations

from ..health_ranges import is_release, matches, parse, show
from .base import Ctx, Mod, finding, loader_name, disable

LOADER_IDS = {"fabric": ("fabricloader", "fabric-loader"), "quilt": ("quilt_loader", "quilt-loader"),
              "forge": ("forge",), "neoforge": ("neoforge",)}


def _raw(rule_id, severity, title, detail, fix=None, evidence="declared"):
    return {"rule_id": rule_id, "severity": severity, "title": title, "detail": detail, "fix": fix, "evidence": evidence}


def check_mod(mod: Mod, mc: str, loader: str, loader_version: str, accepted: list[str]) -> list[dict]:
    """Raw findings about one jar, as plain data (they are stored in the cache)."""
    if mod.error:
        sev = "red" if loader in ("forge", "neoforge") else "amber"
        return [_raw("bad_jar", sev, f"{mod.file} is not a readable mod file",
                     "The file is damaged or is not a .jar. The loader may stop when it reaches it.", "disable", "heuristic")]
    if not mod.variants:
        v = parse(mc)
        if loader == "forge" and v and v[0][0] == 1 and v[0][:2] < (1, 13):
            return []   # Forge before 1.13 describes mods in mcmod.info, which is not read
        return [_raw("no_metadata", "blue", f"No mod information found in {mod.file}",
                     "It may be a library, or built for a loader VortexMC does not read. Check it if the game does not list it.", None, "heuristic")]
    meta = mod.meta(accepted)
    if meta is None or meta["loader"] not in accepted:
        names = " and ".join(loader_name(x) for x in sorted(mod.variants))
        mine = loader_name(loader) if loader else "plain Minecraft"
        return [_raw("wrong_loader", "red", f"Built for {names}, but this instance uses {mine}",
                     f"The jar only contains {names} metadata, so {mine} will not load it (or stops with an error).", "disable")]
    out = []
    for need in meta.get("needs", []):
        if need["id"] == "minecraft" and is_release(mc) and matches(meta["loader"], need["range"], mc) is False:
            out.append(_raw("wrong_mc", "red", f"Made for Minecraft {show(need['range'])}, this instance is {mc}",
                            f"The mod declares it needs Minecraft {show(need['range'])}.", "wrong_mc"))
        ids = LOADER_IDS.get(loader, ())
        if need["id"] in ids and meta["loader"] == loader and loader_version \
                and matches(loader, need["range"], loader_version) is False:
            out.append(_raw("old_loader", "red", f"Needs {loader_name(loader)} {show(need['range'])}, this instance has {loader_version}",
                            f"The mod declares it needs {loader_name(loader)} {show(need['range'])}.", "old_loader"))
    for bad in meta.get("incompat", []):
        if bad["id"] == "minecraft" and bad["hard"] and is_release(mc) and matches(meta["loader"], bad["range"], mc) is True:
            out.append(_raw("wrong_mc", "red", f"Declares it does not work with Minecraft {mc}",
                            f"The mod lists Minecraft {show(bad['range'])} as broken.", "wrong_mc"))
    return out


def run(ctx: Ctx) -> list[dict]:
    out = []
    for mod in ctx.enabled:
        for raw in ctx.per_mod.get(mod.path, []):
            if raw["rule_id"] in ("sides_server_only",):
                continue
            fixes = []
            if raw["fix"] == "old_loader":
                fixes = [{"type": "update_loader", "label": f"Update {loader_name(ctx.loader)}", "loader": ctx.loader}, disable(mod)]
            elif raw["fix"] == "wrong_mc":
                fixes = ([{"type": "update", "label": f"Update {mod.title}", "path": mod.path}] if mod.entry.get("project_id") else
                         [{"type": "find", "label": "Find a matching version", "query": mod.title}]) + [disable(mod)]
            elif raw["fix"] == "disable":
                fixes = [disable(mod)]
            out.append(finding(raw["rule_id"], raw["severity"], raw["title"], raw["detail"], mods=[mod],
                               evidence=raw["evidence"], fixes=fixes))
    if not ctx.loader and not ctx.horizon:
        jars = [m for m in ctx.enabled if not m.error]
        if jars:
            out.append(finding("no_loader", "amber", f"{len(jars)} mod file{'s' if len(jars) != 1 else ''} but no mod loader",
                               "Plain Minecraft does not load mods. Choose Fabric, Quilt, Forge or NeoForge in the Mod loader card.",
                               mods=jars[:6], evidence="declared"))
    return out
