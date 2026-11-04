"""Turn a parsed pack into what would be downloaded: items shaped like install-plan items, plus what is left out and why.

Modrinth packs carry direct links; CurseForge packs only name project and file ids, which are looked up through the
API. A file that cannot be fetched safely (author blocks third-party downloads, link on an untrusted host, file
removed, unsupported type) is listed in `skipped` instead of being guessed at. Nothing is downloaded here.
"""
from __future__ import annotations

import re
from pathlib import PurePosixPath
from typing import Callable
from urllib.parse import urlsplit

from ..core.errors import ValidationError
from .content_types import page_host_ok, safe_filename
from .curseforge import PACK_FOLDER
from .modpack_formats import cf_download_host_ok, game_path, mr_download_host_ok

CDN_FILE = re.compile(r"^https://cdn\.modrinth\.com/data/([A-Za-z0-9_-]{1,64})/versions/([A-Za-z0-9_-]{1,64})/")
KIND_BY_FOLDER = {"mods": "mod", "resourcepacks": "resourcepack", "shaderpacks": "shader"}


HostOk = Callable[[str, str], bool]   # (format, url) -> may a file be fetched from there


def default_host_ok(fmt: str, url: str) -> bool:
    return mr_download_host_ok(url) if fmt == "mrpack" else cf_download_host_ok(url)


def attribution(url: str) -> tuple[str, str, str]:
    """(source, project id, version id) read from a Modrinth CDN link, else ("modpack", "", "")."""
    m = CDN_FILE.match(url)
    return ("modrinth", m.group(1), m.group(2)) if m else ("modpack", "", "")


def kind_of(path: str) -> str:
    return KIND_BY_FOLDER.get(path.split("/")[0], "other")


def _skip(title: str, code: str, reason: str, page: str = "") -> dict:
    return {"title": title, "code": code, "reason": reason, "page": page if page_host_ok(page) else ""}


def _item(*, source: str, project_id: str, version_id: str, title: str, path: str, url: str, size, sha1, sha512,
          optional: bool) -> dict:
    return {"role": "modpack", "source": source, "project_id": project_id, "title": title, "version_id": version_id,
            "version": "", "channel": "release", "name": title, "kind": kind_of(path), "path": path, "action": "install",
            "replaces": None, "optional": optional,
            "file": {"name": PurePosixPath(path).name, "url": url, "size": size, "sha1": sha1, "sha512": sha512 or None}}


def _modrinth(pack: dict, clients: dict, host_ok: HostOk) -> tuple[list[dict], list[dict], int]:
    items, skipped, server_only = [], [], 0
    for f in pack["files"]:
        if f["client"] == "unsupported":
            server_only += 1
            continue
        stem = PurePosixPath(f["path"]).stem
        url = next((u for u in f["urls"] if host_ok("mrpack", u)), None)
        if url is None:
            skipped.append(_skip(stem, "bad_host", "Its download link is not on a trusted site."))
            continue
        source, pid, vid = attribution(url)
        items.append(_item(source=source, project_id=pid, version_id=vid, title=stem, path=f["path"], url=url, size=f["size"], sha1=f["sha1"], sha512=f["sha512"],
                           optional=f["client"] == "optional"))
    ids = sorted({i["project_id"] for i in items if i["project_id"]})
    try:  # nicer names are a convenience: never let a lookup failure stop a pack
        names = {}
        for n in range(0, len(ids), 100):
            names.update(clients["modrinth"].titles(ids[n:n + 100]))
        for i in items:
            i["title"] = names.get(i["project_id"]) or i["title"]
    except Exception:  # noqa: BLE001
        pass
    return items, skipped, server_only


def _curseforge(pack: dict, clients: dict, host_ok: HostOk) -> tuple[list[dict], list[dict], int]:
    cf = clients["curseforge"]
    files = cf.files_by_ids([f["file_id"] for f in pack["cf_files"]])
    projects = cf.projects_by_ids(sorted({f["project_id"] for f in files.values()}))
    items, skipped = [], []
    for want in pack["cf_files"]:
        got = files.get(want["file_id"])
        proj = projects.get(got["project_id"], {}) if got else {}
        title = proj.get("name") or f"CurseForge file {want['file_id']}"
        page = f"{proj['page'].rstrip('/')}/files/{want['file_id']}" if proj.get("page") else ""
        if not got or not got["available"]:
            skipped.append(_skip(title, "missing", "This file was removed from CurseForge.", page))
            continue
        folder = PACK_FOLDER.get(proj.get("class_id"))
        if not folder:
            skipped.append(_skip(title, "unsupported", "This kind of content is not installed from packs yet.", page))
            continue
        if not got["url"]:
            skipped.append(_skip(title, "manual_download", "Its author only allows downloads from the CurseForge website.", page))
            continue
        try:
            path = game_path(f"{folder}/{safe_filename(got['name'])}")
        except ValidationError as e:
            skipped.append(_skip(title, "bad_file", e.message))
            continue
        if not host_ok("curseforge", got["url"]):
            skipped.append(_skip(title, "bad_host", "Its download link is not on a trusted site."))
            continue
        items.append(_item(source="curseforge", project_id=got["project_id"], version_id=want["file_id"], title=title, path=path,
                           url=got["url"], size=got["size"], sha1=got["sha1"], sha512=None, optional=not want["required"]))
    return items, skipped, 0


def resolve(pack: dict, clients: dict, host_ok: HostOk = default_host_ok) -> dict:
    """{items, skipped, server_only, hosts, bytes}. May raise NotConfiguredError/NetworkError for CurseForge packs."""
    items, skipped, server_only = (_modrinth if pack["format"] == "mrpack" else _curseforge)(pack, clients, host_ok)
    seen: dict[str, dict] = {}
    for i in items:  # two entries for one path would overwrite each other
        if i["path"].lower() in seen:
            raise ValidationError(f"The pack installs two different files to {i['path']}")
        seen[i["path"].lower()] = i
    hosts = sorted({urlsplit(i["file"]["url"]).hostname or "" for i in items} | ({"api.curseforge.com"} if pack["format"] == "curseforge" else set()))
    return {"items": items, "skipped": skipped, "server_only": server_only, "hosts": hosts,
            "bytes": sum(int(i["file"]["size"] or 0) for i in items)}
