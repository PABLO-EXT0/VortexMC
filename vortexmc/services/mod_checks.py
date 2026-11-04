"""Problems with the mods in one instance. Only one kind is reported: the same mod installed twice.

Dependency, conflict and loader checks are left out on purpose: jar metadata declares version ranges and
"breaks" entries that cannot be judged without the versions, and they produced false alarms (e.g. Sodium with
Iris). M9's launch check may bring them back with version-range support.
Levels: error, warning, tip. Every finding says whether it is `declared` by mod metadata.
"""
from __future__ import annotations

from .content_types import LOADER_PREF
from .modmeta import pick


def analyze(mods: list[dict], loader: str) -> list[dict]:
    """`mods`: scan results (path, title, enabled, variants, mtime). Only turned-on mods are checked."""
    accepted = LOADER_PREF.get(loader, [])
    by_id: dict[str, list[dict]] = {}
    for m in mods:
        meta = pick(m["variants"], accepted) if m["enabled"] and not m["error"] else None
        if meta:
            by_id.setdefault(meta["id"], []).append(m)
    out = []
    for mod_id, group in by_id.items():
        if len(group) > 1:
            group.sort(key=lambda x: x["mtime"])
            names = " and ".join(f"{x['title']} {x['version']}".strip() for x in group[:3])
            out.append({"level": "warning", "code": "duplicate", "basis": "declared", "paths": [x["path"] for x in group],
                        "message": f"{names} are the same mod ({mod_id}), so the game may refuse to start.",
                        "fix": {"type": "disable", "path": group[0]["path"]}})
    for n, f in enumerate(out):
        f["id"] = n
    return out
