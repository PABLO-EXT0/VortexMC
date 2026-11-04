"""Modrinth API v2: search, versions, projects. Verified against docs.modrinth.com (Nov 2026).

No key needed. A unique User-Agent is required and requests are limited to about 300 per minute per IP,
so everything is cached and the web client backs off on the rate-limit headers.
"""
from __future__ import annotations

import json
from typing import Any

from ..core.errors import NetworkError
from .apicache import ApiCache
from .content_types import check_ref
from .webapi import WebApi

API = "https://api.modrinth.com/v2"
SEARCH_TTL, VERSIONS_TTL, TAGS_TTL = 600, 1800, 86400
SKIP_FILE_TYPES = {"sources-jar", "dev-jar", "javadoc-jar", "signature"}
LOADER_TAGS = {"fabric", "quilt", "forge", "neoforge"}
SORT_INDEX = {"relevance": "relevance", "downloads": "downloads", "updated": "updated", "newest": "newest"}
PAGE_TYPE = {"mod": "mod", "modpack": "modpack", "resourcepack": "resourcepack", "shader": "shader", "datapack": "datapack"}


def build_facets(kind: str, mc: str, loaders: list[str], category: str) -> str:
    """Facets are an array of arrays: inner lists are OR, outer lists are AND.

    Data packs are mods whose loader is "datapack" on Modrinth, so they are found through categories.
    """
    groups: list[list[str]] = [["project_type:mod" if kind == "datapack" else f"project_type:{kind}"]]
    if kind == "datapack":
        groups.append(["categories:datapack"])
    if mc:
        groups.append([f"versions:{mc}"])
    if loaders:
        groups.append([f"categories:{x}" for x in loaders])
    if category:
        groups.append([f"categories:{category}"])
    return json.dumps(groups)


def hit(h: dict, kind: str) -> dict:
    slug = h.get("slug") or h.get("project_id")
    return {"source": "modrinth", "id": str(h.get("project_id") or ""), "slug": str(slug or ""), "kind": kind,
            "title": h.get("title") or "", "summary": h.get("description") or "", "author": h.get("author") or "",
            "icon": h.get("icon_url") or "", "downloads": int(h.get("downloads") or 0),
            "categories": list(h.get("display_categories") or [])[:4],
            "mc_versions": list(h.get("versions") or []),
            "loaders": [c for c in h.get("categories") or [] if c in LOADER_TAGS],
            "updated": h.get("date_modified") or "",
            "page": f"https://modrinth.com/{PAGE_TYPE[kind]}/{slug}" if slug else ""}


def version(v: dict) -> dict:
    files = [f for f in v.get("files") or [] if isinstance(f, dict) and f.get("file_type") not in SKIP_FILE_TYPES]
    chosen = next((f for f in files if f.get("primary")), files[0] if files else None)
    file = None
    if chosen and chosen.get("url") and chosen.get("filename"):
        file = {"name": chosen["filename"], "url": chosen["url"], "size": chosen.get("size"),
                "sha1": (chosen.get("hashes") or {}).get("sha1")}
    deps = [{"project_id": d.get("project_id"), "version_id": d.get("version_id"),
             "type": str(d.get("dependency_type") or "required").lower()}
            for d in v.get("dependencies") or [] if isinstance(d, dict) and (d.get("project_id") or d.get("version_id"))]
    return {"source": "modrinth", "project_id": str(v.get("project_id") or ""), "id": str(v.get("id") or ""),
            "name": v.get("name") or v.get("version_number") or "", "number": v.get("version_number") or "",
            "channel": v.get("version_type") or "release", "date": v.get("date_published") or "",
            "mc_versions": list(v.get("game_versions") or []), "loaders": list(v.get("loaders") or []),
            "downloadable": file is not None, "file": file, "deps": deps}


def _list(data: Any, what: str) -> list:
    if not isinstance(data, list):
        raise NetworkError(f"Modrinth sent invalid {what}")
    return data


class Modrinth:
    name = "modrinth"

    def __init__(self, cache: ApiCache, base: str = API):
        self.http = WebApi("Modrinth", base, cache)

    def search(self, *, query: str, kind: str, mc: str, loaders: list[str], category: str, sort: str,
               offset: int, limit: int) -> tuple[list[dict], int, bool]:
        data, stale = self.http.get("search", {
            "query": query, "facets": build_facets(kind, mc, loaders, category), "index": SORT_INDEX[sort],
            "offset": offset, "limit": limit}, SEARCH_TTL)
        hits = data.get("hits") if isinstance(data, dict) else None
        if not isinstance(hits, list):
            raise NetworkError("Modrinth sent invalid search results")
        return [hit(h, kind) for h in hits if isinstance(h, dict) and h.get("project_id")], int(data.get("total_hits") or 0), stale

    def versions(self, project_id: str, mc: str, loaders: list[str]) -> list[dict]:
        params = {"include_changelog": "false", "game_versions": json.dumps([mc]) if mc else "",
                  "loaders": json.dumps(loaders) if loaders else ""}
        data, _ = self.http.get(f"project/{check_ref(project_id, 'project id')}/version", params, VERSIONS_TTL)
        return [version(v) for v in _list(data, "versions") if isinstance(v, dict)]

    def version(self, project_id: str, version_id: str) -> dict:
        data, _ = self.http.get(f"version/{check_ref(version_id, 'version id')}", None, VERSIONS_TTL)
        if not isinstance(data, dict):
            raise NetworkError("Modrinth sent an invalid version")
        return version(data)

    def titles(self, ids: list[str]) -> dict[str, str]:
        if not ids:
            return {}
        data, _ = self.http.get("projects", {"ids": json.dumps([check_ref(i, "project id") for i in ids])}, TAGS_TTL)
        return {str(p.get("id")): p.get("title") or "" for p in _list(data, "projects") if isinstance(p, dict)}

    def categories(self, kind: str) -> list[dict]:
        data, _ = self.http.get("tag/category", None, TAGS_TTL)
        wanted = "mod" if kind == "datapack" else kind
        out = []
        for c in _list(data, "categories"):
            if isinstance(c, dict) and c.get("project_type") == wanted and c.get("name") not in LOADER_TAGS:
                out.append({"slug": str(c["name"]), "name": str(c["name"]).replace("-", " ").title()})
        return out

    def files_by_hashes(self, sha1s: list[str]) -> dict[str, dict]:
        """{sha1: {project_id, version_id, name, url, size, sha512}} for files Modrinth knows (used by pack export)."""
        out: dict[str, dict] = {}
        for n in range(0, len(sha1s), 200):
            body = self.http.post("version_files", {"hashes": sha1s[n:n + 200], "algorithm": "sha1"})
            if not isinstance(body, dict):
                raise NetworkError("Modrinth sent invalid file data")
            for digest, v in body.items():
                if not isinstance(v, dict):
                    continue
                f = next((x for x in v.get("files") or [] if isinstance(x, dict) and (x.get("hashes") or {}).get("sha1") == digest), None)
                if f and f.get("url"):
                    out[digest] = {"project_id": str(v.get("project_id") or ""), "version_id": str(v.get("id") or ""),
                                   "name": f.get("filename") or "", "url": f["url"], "size": f.get("size"),
                                   "sha512": (f.get("hashes") or {}).get("sha512")}
        return out
