"""Horizon's own mods: wrong game or mod API, missing pack members, duplicate ids, unsigned native code, taken-down files, stale builds.

Each fix names only files and registry ids the rule found. None can compile: the stale-build fix opens the Mods tab, where the
trust prompt is. Mods turned off are nobody's problem, so most rules look only at what is on.
"""
from __future__ import annotations

from collections import defaultdict
from dataclasses import dataclass

from .base import Ctx, finding


@dataclass(frozen=True)
class _Named:
    path: str
    title: str


def _mod(row: dict) -> _Named:
    return _Named(row["file"], row["name"] or row["id"])


def _off(rows: list[dict], label: str = "") -> dict:
    return {"type": "horizon_off", "label": label or (f"Turn off {rows[0]['name']}" if len(rows) == 1 else f"Turn off {len(rows)} mods"), "files": [r["file"] for r in rows]}


def _update(row: dict) -> dict:
    return {"type": "horizon_update", "label": f"Update to {row['update']['version']}", "files": [row["file"]]}


def run(ctx: Ctx) -> list[dict]:
    if not ctx.horizon or not ctx.horizon_facts:
        return []
    facts = ctx.horizon_facts
    rows, found = facts["rows"], []
    on = [r for r in rows if r["enabled"]]
    for row in on:
        compat = row["compat"]
        if compat["state"] != "ok" and not (row["kind"] == "native" and "other mods" in compat["text"]):   # a split pin is the commit rule's finding
            can_update = row["update"] and not row["update"]["blocked"]
            found.append(finding("horizon_mod_version", "amber", f"{row['name']} does not fit this game", f"{compat['text']}. The game skips it or fails to start with it.",
                                 mods=[_mod(row)], fixes=[*([_update(row)] if can_update else []), _off([row])]))
        if row["revoked"]:
            found.append(finding("horizon_mod_revoked", "red", f"{row['name']} was taken down", f"Horizon's registry took this file down: {row['revoked']}", mods=[_mod(row)], fixes=[_off([row])]))
    unsigned = [r for r in on if r["kind"] == "native" and r["signature"] == "unsigned" and not r["revoked"]]
    if unsigned:
        found.append(finding("horizon_unsigned_native", "amber", f"{len(unsigned)} unsigned native mod{'s' if len(unsigned) != 1 else ''}",
                             "These mods compile into the game and run with your full access. Nothing vouches for them: they are not signed and did not come from Horizon's registry.",
                             mods=[_mod(r) for r in unsigned[:6]], fixes=[_off(unsigned)]))
    by_id = defaultdict(list)
    for row in rows:
        if row["id"] and row["kind"] in ("native", "content"):
            by_id[row["id"]].append(row)
    for mod_id, same in sorted(by_id.items()):
        if len(same) > 1:
            spare = sorted(same, key=lambda r: (r["file"] == f"{'horizon-native-mods' if r['kind'] == 'native' else 'horizon-mods'}/{mod_id}.{'hnmod' if r['kind'] == 'native' else 'hmod'}", r["version"]))[:-1]
            found.append(finding("horizon_duplicate_id", "amber", f"{mod_id} is installed {len(same)} times", "Two files share one mod id, so one switch controls both and only one is used.",
                                 mods=[_mod(r) for r in same], fixes=[{"type": "horizon_remove", "label": f"Move {spare[0]['file'].rsplit('/', 1)[-1]} to the trash", "files": [r["file"] for r in spare]}]))
    have = {r["id"]: r for r in rows}
    missing = sorted({(q["id"], q["pack"]) for q in facts.get("requires", []) if q["on"] and q["id"] not in have})
    if missing:
        names = ", ".join(i for i, _ in missing[:6])
        found.append(finding("horizon_missing_dep", "amber", "A modpack's mods are missing", f"{missing[0][1]} lists {names}, which is no longer installed.", key=names,
                             fixes=[{"type": "horizon_install", "label": f"Install {len(missing)} mod{'s' if len(missing) != 1 else ''}", "projects": [i for i, _ in missing[:20]]}]))
    status = facts.get("status") or {}
    if status.get("state") in ("needs_rebuild", "not_built", "failed"):
        text = {"needs_rebuild": "The mods turned on changed since the last build, so the modded game has to be prepared again.", "not_built": "The native mods turned on have not been built into the game yet.",
                "failed": "The last build failed, so there is no game for the mods turned on."}[status["state"]]
        found.append(finding("horizon_stale_build", "red", "The modded game needs preparing", text, fixes=[{"type": "horizon_prepare", "label": "Open Mods to prepare"}], key=status["state"]))
    return found
