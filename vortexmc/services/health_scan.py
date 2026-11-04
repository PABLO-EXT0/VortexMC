"""Read an instance's mods folder once, quickly, and remember it: file hash and jar metadata, kept by file identity.

An untouched jar is never opened again (not even in a later session): its hash is found by (path, size, mtime) and
its metadata by hash. A changed jar has a new identity, so it can never be served stale answers.
"""
from __future__ import annotations

import logging
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

from ..core.security import hash_file
from .content_store import DISABLED
from .health_cache import HealthCache, NullCache
from .health_rules.base import Mod
from .modmeta import read_mod

log = logging.getLogger(__name__)

MAX_FILES = 3000
WORKERS = 4
MEMO_LIMIT = 8000


class ModIndex:
    def __init__(self, cache: HealthCache | None = None):
        self.cache = cache or NullCache()
        self._sha: dict[str, str] = {}
        self._meta: dict[str, dict] = {}

    def read(self, folder: Path, tracked: dict[str, dict]) -> list[Mod]:
        """Every .jar (turned on) and .jar.disabled (turned off) in `folder`, in name order."""
        found: dict[str, tuple[Path, bool, object]] = {}
        for f in sorted(folder.iterdir(), key=lambda p: p.name.lower()) if folder.is_dir() else []:
            off = f.name.lower().endswith(".jar" + DISABLED)
            plain = f.name[: -len(DISABLED)] if off else f.name
            if not plain.lower().endswith(".jar") or len(found) >= MAX_FILES:
                continue
            try:
                if not f.is_file():
                    continue
                st = f.stat()
            except OSError:
                continue
            if off and plain in found:   # both exist: the turned-on one wins
                continue
            found[plain] = (f, not off, st)
        keys = {plain: f"{f}|{st.st_size}|{st.st_mtime_ns}" for plain, (f, _, st) in found.items()}
        sha = self._hashes(found, keys)
        meta = self._metas(found, sha)
        out = []
        for plain, (f, enabled, st) in found.items():
            m = meta[plain]
            path = f"mods/{plain}"
            out.append(Mod(path=path, file=f.name, enabled=enabled, size=st.st_size, mtime=st.st_mtime, sha1=sha[plain],
                           variants=m["variants"], error=m["error"], entry=tracked.get(path, {})))
        return out

    def _hashes(self, found: dict, keys: dict[str, str]) -> dict[str, str]:
        sha = {p: self._sha[k] for p, k in keys.items() if k in self._sha}
        todo = [p for p in keys if p not in sha]
        for key, value in self.cache.get_many("file_hash", [keys[p] for p in todo]).items():
            sha[next(p for p in todo if keys[p] == key)] = value
        todo = [p for p in keys if p not in sha]

        def one(plain: str) -> tuple[str, str]:
            try:
                return plain, hash_file(found[plain][0])
            except OSError:
                return plain, ""
        with ThreadPoolExecutor(WORKERS) as pool:
            fresh = dict(pool.map(one, todo))
        sha.update(fresh)
        self.cache.put_many("file_hash", {keys[p]: v for p, v in fresh.items() if v})
        if len(self._sha) > MEMO_LIMIT:
            self._sha.clear()
        self._sha.update({keys[p]: v for p, v in sha.items()})
        return sha

    def _metas(self, found: dict, sha: dict[str, str]) -> dict[str, dict]:
        meta = {p: self._meta[s] for p, s in sha.items() if s in self._meta}
        todo = [p for p in sha if p not in meta]
        stored = self.cache.get_many("mod_meta", [sha[p] for p in todo if sha[p]])
        for p in todo:
            if sha[p] in stored:
                meta[p] = stored[sha[p]]
        todo = [p for p in sha if p not in meta]

        def one(plain: str) -> tuple[str, dict]:
            return plain, read_mod(found[plain][0])
        with ThreadPoolExecutor(WORKERS) as pool:
            fresh = dict(pool.map(one, todo))
        meta.update(fresh)
        self.cache.put_many("mod_meta", {sha[p]: v for p, v in fresh.items() if sha[p]})
        if len(self._meta) > MEMO_LIMIT:
            self._meta.clear()
        self._meta.update({sha[p]: v for p, v in meta.items() if sha[p]})
        return meta
