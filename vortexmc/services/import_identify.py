"""The opt-in Modrinth step of an import: which of the copied mods are known there, so updates can find them.

Sends the sha1 of each mod file to api.modrinth.com (`POST /version_files`, docs.modrinth.com, Nov 2026) and nothing else:
no names, no paths, no account. A failed lookup never fails the import; the mods then simply stay "added by hand".
Unknown mods are left out of content.json and keep their "manual" badge.
"""
from __future__ import annotations

import logging
import re
from pathlib import PurePosixPath

from ..core.errors import VortexError
from .content_store import DISABLED, ContentStore

log = logging.getLogger(__name__)

HOST = "api.modrinth.com"
_SHA1 = 40
TITLE_BATCH = 100
MODRINTH_ID = re.compile(r"[A-Za-z0-9]{1,32}\Z")


def plain_path(path: str) -> str:
    return path[:-len(DISABLED)] if path.endswith(DISABLED) else path


def identify(modrinth, store: ContentStore, instance: dict, hashes: dict[str, str]) -> dict:
    """`hashes` is {path: sha1} of the copied mod jars. Returns {checked, matched, failed}."""
    wanted = {sha: plain_path(p) for p, sha in hashes.items() if isinstance(sha, str) and len(sha) == _SHA1}
    if not wanted:
        return {"checked": 0, "matched": 0, "failed": False}
    try:
        found = modrinth.files_by_hashes(sorted(wanted))
        ids = sorted({f["project_id"] for f in found.values() if f.get("project_id")})
        titles = {}
        for n in range(0, len(ids), TITLE_BATCH):      # a GET: hundreds of ids would not fit in one address
            titles.update(modrinth.titles(ids[n:n + TITLE_BATCH]))
        entries = {}
        for sha, f in found.items():
            path = wanted.get(sha)
            if path is None or not MODRINTH_ID.match(str(f.get("project_id"))) or not MODRINTH_ID.match(str(f.get("version_id"))):   # untrusted: only hashes asked about
                continue
            entries[path] = {"source": "modrinth", "project_id": f["project_id"], "version_id": f["version_id"],
                             "title": titles.get(f["project_id"]) or PurePosixPath(path).stem, "kind": "mod", "version": "",
                             "role": "main", "sha1": sha, "size": f.get("size"), "loader": instance.get("loader") or "",
                             "mc_version": instance["mc_version"]}
        if entries:
            store.record(instance["id"], entries, [])
        return {"checked": len(wanted), "matched": len(entries), "failed": False}
    except VortexError as e:
        log.info("The Modrinth lookup failed: %s", e)
        return {"checked": len(wanted), "matched": 0, "failed": True}
