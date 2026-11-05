"""Shared rules for Modrinth/CurseForge content: kinds, loader preferences, version choice, safe file names.

Normalized shapes (plain dicts, so they go straight to the UI):
  hit      {source, id, slug, kind, title, summary, author, icon, downloads, categories, mc_versions,
            loaders, builds?, updated, page, manual?}
  version  {source, project_id, id, name, number, channel, date, mc_versions, loaders, downloadable,
            file: {name, url, size, sha1} | None, deps: [{project_id, version_id, type}]}
"""
from __future__ import annotations

import re
from pathlib import Path
from typing import Any
from urllib.parse import urlsplit

from ..core.errors import ValidationError

KINDS = ("mod", "modpack", "resourcepack", "shader", "datapack")
SOURCES = ("modrinth", "curseforge")
SORTS = ("relevance", "downloads", "updated", "newest")
TARGET_DIR = {"mod": "mods", "resourcepack": "resourcepacks", "shader": "shaderpacks"}
LOADER_KINDS = ("mod", "modpack")  # the only kinds that depend on a mod loader
# Quilt runs Fabric mods too, so a Quilt instance prefers Quilt builds and accepts Fabric ones.
LOADER_PREF = {"fabric": ["fabric"], "quilt": ["quilt", "fabric"], "forge": ["forge"], "neoforge": ["neoforge"]}
CHANNEL_RANK = {"release": 0, "beta": 1, "alpha": 2}
FILE_EXTENSIONS = ("jar", "zip")
DOWNLOAD_HOSTS = ("modrinth.com", "forgecdn.net", "curseforge.com")
PAGE_HOSTS = ("modrinth.com", "curseforge.com")
REF = re.compile(r"^[A-Za-z0-9_-]{1,64}\Z")
SLUG = re.compile(r"^[a-z0-9][a-z0-9_-]{0,63}\Z")
_BAD_NAME_CHARS = re.compile(r'[<>:"/\\|?*\x00-\x1f]')
_RESERVED = {"con", "prn", "aux", "nul", *(f"com{i}" for i in range(1, 10)), *(f"lpt{i}" for i in range(1, 10))}


def check_kind(value: Any) -> str:
    if value not in KINDS:
        raise ValidationError(f"Unknown content type: {value}")
    return value


def check_ref(value: Any, what: str) -> str:
    """A project/version id or slug from a site: letters, digits, dash, underscore only."""
    if not isinstance(value, str) or not REF.match(value):
        raise ValidationError(f"Bad {what}")
    return value


def check_num(value: Any, what: str) -> int:
    """CurseForge ids are whole numbers."""
    if not isinstance(value, str) or not value.isdigit() or len(value) > 12:
        raise ValidationError(f"Bad {what}")
    return int(value)


def loaders_for(kind: str, loader: str) -> list[str]:
    """Loader names to accept for this kind (empty: the kind does not depend on a loader)."""
    return list(LOADER_PREF.get(loader, [])) if kind in LOADER_KINDS and loader else []


def hit_compatible(hit: dict, mc: str, loaders: list[str]) -> bool | None:
    """Does a search hit have a build for (mc, loaders)? None when nothing was asked."""
    if not mc and not loaders:
        return None
    builds = hit.get("builds")
    if builds is not None:  # CurseForge says exactly which (version, loader) pairs exist
        return any((not mc or b[0] == mc) and (not loaders or b[1] in loaders) for b in builds)
    if mc and mc not in (hit.get("mc_versions") or []):
        return False
    return not loaders or any(x in (hit.get("loaders") or []) for x in loaders)


def version_compatible(version: dict, mc: str, loaders: list[str]) -> bool:
    if mc and mc not in version.get("mc_versions", []):
        return False
    return not loaders or any(x in version.get("loaders", []) for x in loaders)


def pick_best(versions: list[dict], mc: str, loaders: list[str]) -> dict | None:
    """Newest release that fits; betas and alphas only when nothing better exists.

    Downloadable builds win over ones a launcher cannot fetch, and a preferred loader (Quilt before
    Fabric) wins over a fallback one.
    """
    fits = [v for v in versions if version_compatible(v, mc, loaders)]

    def loader_rank(v: dict) -> int:
        ranks = [loaders.index(x) for x in v.get("loaders", []) if x in loaders]
        return min(ranks) if ranks else len(loaders)

    fits.sort(key=lambda v: v.get("date") or "", reverse=True)  # stable: newest first within equal ranks
    fits.sort(key=lambda v: (not v.get("downloadable"), CHANNEL_RANK.get(v.get("channel"), 3), loader_rank(v)))
    return fits[0] if fits else None


def safe_filename(name: Any) -> str:
    """A file name from a site, checked before it becomes a path inside an instance."""
    if (not isinstance(name, str) or not name or len(name) > 200 or name != name.strip()
            or name.startswith(".") or name.endswith(".") or _BAD_NAME_CHARS.search(name)
            or name != Path(name).name):
        raise ValidationError(f"The site sent an unsafe file name: {str(name)[:60]!r}")
    stem, _, ext = name.rpartition(".")
    if ext.lower() not in FILE_EXTENSIONS or not stem:
        raise ValidationError(f"Unexpected file type: {name}")
    if stem.split(".")[0].lower() in _RESERVED:
        raise ValidationError(f"Unusable file name: {name}")
    return name


def _host_in(url: Any, hosts: tuple[str, ...], https_only: bool = True) -> bool:
    try:
        parts = urlsplit(url)
    except (TypeError, ValueError):
        return False
    host = (parts.hostname or "").lower()
    if https_only and parts.scheme != "https":
        return False
    return any(host == h or host.endswith("." + h) for h in hosts)


def download_host_ok(url: Any) -> bool:
    """Files only come from the sites' own CDNs, whatever an API answer says."""
    return _host_in(url, DOWNLOAD_HOSTS)


def page_host_ok(url: Any) -> bool:
    return _host_in(url, PAGE_HOSTS)
