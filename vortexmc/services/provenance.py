"""Where installed files came from, and whether they are still what was installed.

`content.json` records, for every file VortexMC installed, its source (Modrinth or CurseForge) and the sha1 the site
published for it. A file's state is:
  verified    it is on disk with exactly the hash that was checked when it was downloaded
  modified    it differs from what was installed (edited, replaced or corrupted since)
  unverified  installed from a site, but the site published no hash to compare against
  manual      not installed by VortexMC: it came from somewhere else, nothing about it has been checked
Hashes are cached by (path, size, mtime), so re-opening the mod list does not read every jar again.
"""
from __future__ import annotations

import logging
from pathlib import Path

from ..core.errors import VortexError
from ..core.security import hash_file, safe_join
from .content_store import DISABLED, ContentStore
from .instances import Instances

log = logging.getLogger(__name__)

SOURCES = {"modrinth": "Modrinth", "curseforge": "CurseForge"}
MAX_CACHE = 6000


class Provenance:
    def __init__(self, instances: Instances, store: ContentStore):
        self.instances, self.store = instances, store
        self._hashes: dict[tuple, str] = {}

    def _sha1(self, path: Path) -> str | None:
        try:
            st = path.stat()
        except OSError:
            return None
        key = (str(path), st.st_size, st.st_mtime_ns)
        if key not in self._hashes:
            if len(self._hashes) > MAX_CACHE:
                self._hashes.clear()
            try:
                self._hashes[key] = hash_file(path)
            except OSError:
                return None
        return self._hashes[key]

    def state(self, game: Path, rel: str, entry: dict | None) -> dict:
        """{state, source, source_name, recorded}: one file. `rel` is the plain path (`mods/x.jar`), on or off."""
        if not entry:
            return {"state": "manual", "source": "", "source_name": "", "reason": "Not installed by VortexMC, so it was never checked against Modrinth or CurseForge."}
        source = str(entry.get("source", ""))
        base = {"source": source, "source_name": SOURCES.get(source, source[:24])}
        recorded = entry.get("sha1")
        try:
            plain = safe_join(game, rel)
        except VortexError:   # content.json is a file on disk, so its paths are checked like any other
            return {**base, "state": "modified", "reason": "The recorded path is not valid."}
        here = plain if plain.is_file() else plain.with_name(plain.name + DISABLED)
        if not isinstance(recorded, str) or len(recorded) != 40:
            return {**base, "state": "unverified", "reason": "The site published no hash for this file, so it could not be checked."}
        try:
            size = here.stat().st_size
        except OSError:
            return {**base, "state": "modified", "reason": "The file is missing."}
        want = entry.get("size")
        if isinstance(want, int) and want != size:
            return {**base, "state": "modified", "reason": "The file's size no longer matches what was installed."}
        current = self._sha1(here)
        if current is None:
            return {**base, "state": "modified", "reason": "The file could not be read."}
        if current != recorded.lower():
            return {**base, "state": "modified", "reason": "The file's hash differs from the one checked when it was installed."}
        return {**base, "state": "verified", "reason": "The hash matched the site's when it was installed, and still does."}

    def states(self, instance_id: str, paths: list[str]) -> dict[str, dict]:
        """{path: state} for the given plain paths."""
        game, tracked = self.instances.game_dir(instance_id), self.store.read(instance_id)
        return {p: self.state(game, p, tracked.get(p)) for p in paths}

    def drift(self, instance_id: str, task=None) -> dict:
        """Everything tracked in an instance: {checked, modified: [{path, title, reason}], unverified}. Hashes the files."""
        game, tracked = self.instances.game_dir(instance_id), self.store.read(instance_id)
        modified, unverified = [], 0
        for n, (path, entry) in enumerate(tracked.items()):
            if task is not None:
                task.check_cancelled()
            try:
                st = self.state(game, path, entry)
            except (VortexError, ValueError, OSError):
                continue
            if st["state"] == "modified":
                modified.append({"path": path, "title": str(entry.get("title") or Path(path).stem)[:80], "reason": st["reason"]})
            elif st["state"] == "unverified":
                unverified += 1
        return {"checked": len(tracked), "modified": modified[:200], "modified_count": len(modified), "unverified": unverified}
