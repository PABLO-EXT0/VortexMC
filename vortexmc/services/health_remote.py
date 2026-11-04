"""Conflicts that Modrinth itself declares ("incompatible" dependencies of a mod version).

Looking them up needs the network, so it only ever happens in the background scan, one request per mod version, and
the answer is kept in the health cache for good (a published version never changes). The launch-time check reads
the cache only and never waits for the network.
"""
from __future__ import annotations

import logging
from concurrent.futures import ThreadPoolExecutor
from typing import Callable

from ..core.errors import VortexError
from .health_cache import HealthCache

log = logging.getLogger(__name__)

MAX_PER_SCAN = 120
WORKERS = 4


def _key(version_id: str) -> str:
    return f"modrinth|{version_id}"


def _wanted(entries: dict[str, dict]) -> list[tuple[str, str]]:
    """[(project_id, version_id)] of the Modrinth mods VortexMC installed."""
    out = []
    for e in entries.values():
        if e.get("source") == "modrinth" and e.get("kind", "mod") == "mod" and e.get("project_id") and e.get("version_id"):
            out.append((e["project_id"], e["version_id"]))
    return list(dict.fromkeys(out))


class Remote:
    def __init__(self, cache: HealthCache, modrinth: Callable[[], object]):
        self.cache = cache
        self._modrinth = modrinth

    def cached(self, entries: dict[str, dict]) -> dict[str, list[str]]:
        """{version id: [incompatible project ids]} for everything already looked up."""
        ids = [v for _, v in _wanted(entries)]
        found = self.cache.get_many("remote", [_key(v) for v in ids])
        return {v: found[_key(v)] for v in ids if _key(v) in found and found[_key(v)]}

    def missing(self, entries: dict[str, dict]) -> list[tuple[str, str]]:
        wanted = _wanted(entries)
        have = self.cache.get_many("remote", [_key(v) for _, v in wanted])
        return [(p, v) for p, v in wanted if _key(v) not in have][:MAX_PER_SCAN]

    def fill(self, entries: dict[str, dict], should_stop: Callable[[], bool] = lambda: False) -> int:
        """Look up what is missing. Returns how many answers were added; network trouble just leaves them for later."""
        todo = self.missing(entries)
        client = self._modrinth()

        def one(item: tuple[str, str]):
            if should_stop():
                return None
            try:
                version = client.version(*item)
            except VortexError as e:
                log.info("Modrinth lookup for %s failed: %s", item[1], e.message)
                return None
            return item[1], [d["project_id"] for d in version.get("deps", []) if d.get("type") == "incompatible" and d.get("project_id")]
        with ThreadPoolExecutor(WORKERS) as pool:
            results = [r for r in pool.map(one, todo) if r]
        self.cache.put_many("remote", {_key(v): ids for v, ids in results})
        return len(results)
