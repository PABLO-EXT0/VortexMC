"""CurseForge API v1 (api.curseforge.com). Needs an API key from CurseForge: sent as `x-api-key`, never to the UI.

Enum values below were checked against a published client and docs.curseforge.com (Nov 2026):
class ids, ModLoaderType (1 Forge, 4 Fabric, 5 Quilt, 6 NeoForge), FileRelationType (2 optional,
3 required, 5 incompatible, 1/6 embedded), HashAlgo (1 sha1), release types (1/2/3), sort fields.
`modLoaderType` is only honoured together with `gameVersion`. A file's `downloadUrl` is null when its author
disallows distribution through third-party apps: we then never guess a CDN link, the UI sends the player to the page.
"""
from __future__ import annotations

import re
from typing import Any, Callable

from ..core.errors import NetworkError
from .apicache import ApiCache
from .content_types import check_num
from .webapi import WebApi

API = "https://api.curseforge.com/v1"
GAME_ID = 432
CLASS_ID = {"mod": 6, "modpack": 4471, "resourcepack": 12, "shader": 6552, "datapack": 6945}
LOADER_TYPE = {"forge": 1, "fabric": 4, "quilt": 5, "neoforge": 6}
LOADER_NAME = {v: k for k, v in LOADER_TYPE.items()}
SORT_FIELD = {"downloads": 6, "updated": 3, "newest": 11}  # relevance: 2 with a query, else 6
RELEASE = {1: "release", 2: "beta", 3: "alpha"}
RELATION = {3: "required", 2: "optional", 4: "optional", 5: "incompatible", 1: "embedded", 6: "embedded"}
MC_VERSION = re.compile(r"^\d[\w.+-]*\Z")
SEARCH_TTL, FILES_TTL, TAGS_TTL = 600, 1800, 86400
PAGE_SIZE_MAX = 50
INDEX_CAP = 10_000  # index + pageSize may not pass this
BATCH = 100         # ids per lookup request
PACK_FOLDER = {6: "mods", 12: "resourcepacks", 6552: "shaderpacks"}  # class id -> folder, for files named by id in a modpack


def hit(m: dict, kind: str) -> dict:
    logo = m.get("logo") if isinstance(m.get("logo"), dict) else {}
    authors = [a.get("name") for a in m.get("authors") or [] if isinstance(a, dict) and a.get("name")]
    links = m.get("links") if isinstance(m.get("links"), dict) else {}
    builds = [[str(i["gameVersion"]), LOADER_NAME.get(i.get("modLoader"))]
              for i in m.get("latestFilesIndexes") or [] if isinstance(i, dict) and i.get("gameVersion")]
    categories = [c.get("name") for c in m.get("categories") or [] if isinstance(c, dict) and c.get("name")]
    return {"source": "curseforge", "id": str(m.get("id") or ""), "slug": str(m.get("slug") or ""), "kind": kind,
            "title": m.get("name") or "", "summary": m.get("summary") or "", "author": ", ".join(authors[:2]),
            "icon": logo.get("thumbnailUrl") or logo.get("url") or "", "downloads": int(m.get("downloadCount") or 0),
            "categories": categories[:4], "builds": builds,
            "mc_versions": sorted({b[0] for b in builds}), "loaders": sorted({b[1] for b in builds if b[1]}),
            "updated": m.get("dateModified") or "", "page": links.get("websiteUrl") or "",
            "manual": m.get("allowModDistribution") is False}


def version(f: dict, project_id: str) -> dict:
    game = [str(x) for x in f.get("gameVersions") or []]
    hashes = {h.get("algo"): h.get("value") for h in f.get("hashes") or [] if isinstance(h, dict)}
    url = f.get("downloadUrl")
    file = {"name": f.get("fileName"), "url": url, "size": f.get("fileLength"), "sha1": hashes.get(1)} \
        if url and f.get("fileName") else None
    deps = [{"project_id": str(d.get("modId")), "version_id": None, "type": RELATION.get(d.get("relationType"), "unknown")}
            for d in f.get("dependencies") or [] if isinstance(d, dict) and d.get("modId")]
    return {"source": "curseforge", "project_id": str(f.get("modId") or project_id), "id": str(f.get("id") or ""),
            "name": f.get("displayName") or f.get("fileName") or "", "number": f.get("fileName") or "",
            "channel": RELEASE.get(f.get("releaseType"), "release"), "date": f.get("fileDate") or "",
            "mc_versions": [x for x in game if MC_VERSION.match(x)],
            "loaders": [x.lower() for x in game if x.lower() in LOADER_TYPE],
            "downloadable": file is not None, "file": file, "deps": deps}


def _data(body: Any, what: str) -> Any:
    if not isinstance(body, dict) or "data" not in body:
        raise NetworkError(f"CurseForge sent invalid {what}")
    return body["data"]


class CurseForge:
    name = "curseforge"

    def __init__(self, cache: ApiCache, key: Callable[[], str], base: str = API):
        """`key` returns the API key or raises NotConfiguredError."""
        self.http = WebApi("CurseForge", base, cache, headers=lambda: {"x-api-key": key()})

    def search(self, *, query: str, kind: str, mc: str, loaders: list[str], category: str, sort: str,
               offset: int, limit: int) -> tuple[list[dict], int, bool]:
        loader = LOADER_TYPE.get(loaders[0]) if loaders and mc else None  # needs a game version to apply
        params = {"gameId": GAME_ID, "classId": CLASS_ID[kind], "index": offset,
                  "pageSize": min(limit, PAGE_SIZE_MAX, INDEX_CAP - offset),
                  "sortField": SORT_FIELD.get(sort, 2 if query else 6), "sortOrder": "desc",
                  "searchFilter": query, "gameVersion": mc, "modLoaderType": loader, "categoryId": category}
        body, stale = self.http.get("mods/search", params, SEARCH_TTL)
        data = _data(body, "search results")
        total = int((body.get("pagination") or {}).get("totalCount") or 0)
        return [hit(m, kind) for m in data if isinstance(m, dict) and m.get("id")], min(total, INDEX_CAP), stale

    def versions(self, project_id: str, mc: str, loaders: list[str]) -> list[dict]:
        pid = check_num(project_id, "project id")
        loader = LOADER_TYPE.get(loaders[0]) if loaders and mc else None
        body, _ = self.http.get(f"mods/{pid}/files", {"gameVersion": mc, "modLoaderType": loader,
                                                           "index": 0, "pageSize": PAGE_SIZE_MAX}, FILES_TTL)
        return [version(f, str(pid)) for f in _data(body, "files") if isinstance(f, dict) and f.get("isAvailable") is not False]

    def version(self, project_id: str, version_id: str) -> dict:
        pid, vid = check_num(project_id, "project id"), check_num(version_id, "file id")
        body, _ = self.http.get(f"mods/{pid}/files/{vid}", None, FILES_TTL)
        return version(_data(body, "file"), str(pid))

    def titles(self, ids: list[str]) -> dict[str, str]:
        out = {}
        for i in ids:
            body, _ = self.http.get(f"mods/{check_num(i, 'project id')}", None, TAGS_TTL)
            mod = _data(body, "mod")
            out[str(i)] = mod.get("name") or "" if isinstance(mod, dict) else ""
        return out

    def categories(self, kind: str) -> list[dict]:
        body, _ = self.http.get("categories", {"gameId": GAME_ID, "classId": CLASS_ID[kind]}, TAGS_TTL)
        return [{"slug": str(c["slug"]), "name": str(c.get("name") or c["slug"]), "id": str(c["id"])}
                for c in _data(body, "categories") if isinstance(c, dict) and c.get("slug") and c.get("id") and not c.get("isClass")]

    # --- modpack lookups: files and projects named by id, many at once (uncached: they are one-off) ---
    def files_by_ids(self, ids: list[str]) -> dict[str, dict]:
        """{file id: {project_id, name, url, size, sha1, available}}. Ids CurseForge does not know are absent.
        `url` is None when the author disallows distribution through third-party apps."""
        out: dict[str, dict] = {}
        for n in range(0, len(ids), BATCH):
            body = self.http.post("mods/files", {"fileIds": [check_num(i, "file id") for i in ids[n:n + BATCH]]})
            for f in _data(body, "files"):
                if not isinstance(f, dict) or not f.get("id") or not f.get("modId"):
                    continue
                hashes = {h.get("algo"): h.get("value") for h in f.get("hashes") or [] if isinstance(h, dict)}
                url = f.get("downloadUrl")
                out[str(f["id"])] = {"project_id": str(f["modId"]), "name": f.get("fileName") or "", "url": url if isinstance(url, str) and url else None,
                                     "size": f.get("fileLength"), "sha1": hashes.get(1), "available": f.get("isAvailable") is not False}
        return out

    def projects_by_ids(self, ids: list[str]) -> dict[str, dict]:
        """{project id: {name, slug, class_id, page}} for the same lookup."""
        out: dict[str, dict] = {}
        for n in range(0, len(ids), BATCH):
            body = self.http.post("mods", {"modIds": [check_num(i, "project id") for i in ids[n:n + BATCH]], "filterPcOnly": False})
            for m in _data(body, "projects"):
                if isinstance(m, dict) and m.get("id"):
                    links = m.get("links") if isinstance(m.get("links"), dict) else {}
                    out[str(m["id"])] = {"name": m.get("name") or "", "slug": str(m.get("slug") or ""), "class_id": m.get("classId"),
                                         "page": links.get("websiteUrl") or ""}
        return out
