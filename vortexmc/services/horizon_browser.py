"""What the registry browser shows: search with filters, one project's page, and what is new for what is installed.

Everything comes from `index.json`, which is untrusted: text is cut to size and stripped of control characters here, and the
UI only ever puts it in text nodes. Images load only from the registry's own site, the one host the page's CSP lets through.
"""
from __future__ import annotations

import re
from urllib.parse import urlsplit

from .horizon_compat import CODE_FREE
from .horizon_registry import KIND_EXT, Registry

IMAGE_HOSTS = ("horizon-rust.github.io",)
CONTROL = re.compile(r"[\x00-\x08\x0b\x0c\x0e-\x1f\x7f\u202a-\u202e\u2066-\u2069]")
SHOTS = 8
MAX_HITS = 200
SORTS = ("downloads", "name", "newest")


def clean(value: object, limit: int) -> str:
    return CONTROL.sub("", value)[:limit] if isinstance(value, str) else ""


def image_url(value: object) -> str:
    if not isinstance(value, str) or len(value) > 500:
        return ""
    try:
        parts = urlsplit(value)
    except ValueError:
        return ""
    return value if parts.scheme == "https" and parts.hostname in IMAGE_HOSTS and not parts.username and not parts.port else ""


def strings(value: object, count: int, limit: int) -> list[str]:
    return [clean(v, limit) for v in value[:count] if isinstance(v, str)] if isinstance(value, list) else []


def blocked(project: dict, version: dict) -> str:
    """Why this version cannot be installed here, or "". Horizon's list holds kinds VortexMC does not place yet."""
    kind = project.get("kind")
    if kind not in KIND_EXT:
        return "VortexMC cannot install this kind of project yet."
    if kind == "mod" and set(version.get("capabilities") or []) - CODE_FREE:
        return "This mod holds code, which content mods can no longer run."
    return ""


class Browser:
    def __init__(self, registry: Registry):
        self.registry = registry

    def _hit(self, p: dict, v: dict, installed: dict) -> dict:
        hit = self.registry._hit(p, v)
        mine = installed.get(p["id"])
        sha = str(v["file"].get("sha256"))
        hit.update(title=clean(hit["title"], 120), summary=clean(hit["summary"], 200), author=clean(hit["author"], 80),
                   icon=image_url(p.get("icon")), categories=strings(p.get("categories"), 3, 32), published=clean(v.get("published"), 10),
                   hooks=v.get("hooks") if isinstance(v.get("hooks"), int) else None, cannot=blocked(p, v), installed=bool(mine),
                   has_update=bool(mine and mine["sha256"] != sha))
        return hit

    def search(self, query: str, kind: str, category: str, sort: str, game: str, rows: list[dict]) -> dict:
        words = query.lower().split()
        installed = {r["id"]: r for r in rows if r["id"]}
        hits, categories = [], set()
        for p in self.registry._projects():
            if p.get("kind") not in KIND_EXT or (kind and p.get("kind") != kind):
                continue
            version = self.registry._newest(p, game)
            if version is None:
                continue
            categories.update(strings(p.get("categories"), 3, 32))
            text = " ".join(clean(p.get(k), 400) for k in ("id", "name", "summary")).lower() + " " + " ".join(strings(p.get("authors"), 8, 80)).lower()
            if all(w in text for w in words) and (not category or category in (p.get("categories") or [])):
                hits.append(self._hit(p, version, installed))
        order = {"name": lambda h: h["title"].lower(), "newest": lambda h: h["published"]}.get(sort)
        hits.sort(key=order or (lambda h: (-int(h["downloads"]), h["title"].lower())), reverse=sort == "newest")
        return {"hits": hits[:MAX_HITS], "categories": sorted(categories)}

    def detail(self, project_id: str, game: str, rows: list[dict]) -> dict:
        p = self.registry.project(project_id)
        versions = self.registry._versions(p)
        newest = self.registry._newest(p, game) or (versions[0] if versions else None)
        if newest is None:
            raise ValueError("no versions")
        out = self._hit(p, newest, {r["id"]: r for r in rows if r["id"]})
        mine = next((r for r in rows if r["id"] == p["id"]), None)
        out.update(description=clean(p.get("description"), 20_000), tags=strings(p.get("tags"), 10, 24), owners=strings(p.get("owners"), 8, 40),
                   screenshots=[u for u in (image_url(s) for s in (p.get("screenshots") or [])[:SHOTS]) if u], source_url=out["page"],
                   installed_version=mine["version"] if mine else "", game=clean(newest.get("game"), 16), game_ok=not newest.get("game") or newest.get("game") == game,
                   capabilities=strings(newest.get("capabilities"), 16, 40), side=clean(newest.get("side"), 16),
                   requires=[{"id": clean(r.get("id"), 64), "version": clean(r.get("version"), 64)} for r in (newest.get("requires") or [])[:64] if isinstance(r, dict)],
                   revoked=self.registry.revoked(p["id"], str(newest["file"].get("sha256")) ) or "",
                   versions=[{"version": clean(v.get("version"), 64), "published": clean(v.get("published"), 10), "changelog": clean(v.get("changelog"), 6000),
                              "game": clean(v.get("game"), 16), "size": v["file"].get("size") if isinstance(v["file"].get("size"), int) else 0,
                              "fits": not v.get("game") or v.get("game") == game, "revoked": bool(self.registry.revoked(p["id"], str(v["file"].get("sha256"))))}
                             for v in versions[:20]])
        return out
