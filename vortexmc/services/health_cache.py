"""What the compatibility checker remembers between runs, in its own small sqlite file.

Three tables, all keyed so a changed file can never be mistaken for an unchanged one:
  file_hash   (path, size, mtime) -> sha1     so an untouched jar is not read again
  mod_meta    sha1 -> what the jar says about itself (modmeta.read_mod)
  mod_checks  (sha1, Minecraft version, loader, loader version, rules version) -> findings about that one jar
  remote      Modrinth version id -> projects it declares incompatible (filled by the background scan only)
The cache can never break a check: every sqlite error is logged and treated as a miss.
"""
from __future__ import annotations

import json
import logging
import sqlite3
import threading
import time
from pathlib import Path
from typing import Any, Iterable

from ..core.sqlitefix import is_corrupt, set_aside

log = logging.getLogger(__name__)

TABLES = ("file_hash", "mod_meta", "mod_checks", "remote")
KEEP_SECONDS = 90 * 24 * 3600
CHUNK = 400


class HealthCache:
    def __init__(self, db: Path):
        self.db = Path(db)
        self._lock = threading.Lock()
        self._create()

    def _create(self, retry: bool = True) -> None:
        """Tables and expiry. Runs at start-up, so a damaged file is replaced here and never stops the launcher."""
        try:
            with self._connect() as con:
                if con is None:
                    return
                for t in TABLES:
                    con.execute(f"CREATE TABLE IF NOT EXISTS {t} (key TEXT PRIMARY KEY, body TEXT NOT NULL, seen REAL NOT NULL)")
                for t in TABLES:
                    con.execute(f"DELETE FROM {t} WHERE seen < ?", (time.time() - KEEP_SECONDS,))
                con.commit()
        except sqlite3.DatabaseError as e:
            log.warning("Health cache unavailable: %s", e)
            if retry and is_corrupt(e):
                set_aside(self.db)
                self._create(retry=False)

    def _connect(self):
        return _Conn(self)

    def get_many(self, table: str, keys: Iterable[str]) -> dict[str, Any]:
        keys = list(dict.fromkeys(keys))
        out: dict[str, Any] = {}
        with self._lock, self._connect() as con:
            if con is None:
                return out
            try:
                for n in range(0, len(keys), CHUNK):
                    part = keys[n:n + CHUNK]
                    marks = ",".join("?" * len(part))
                    for key, body in con.execute(f"SELECT key, body FROM {table} WHERE key IN ({marks})", part):
                        try:
                            out[key] = json.loads(body)
                        except ValueError:
                            continue
            except sqlite3.Error as e:
                log.warning("Health cache read failed: %s", e)
                if is_corrupt(e):
                    con.close()
                    set_aside(self.db)
        return out

    def put_many(self, table: str, rows: dict[str, Any]) -> None:
        if not rows:
            return
        now = time.time()
        with self._lock, self._connect() as con:
            if con is None:
                return
            try:
                con.executemany(f"INSERT OR REPLACE INTO {table} (key, body, seen) VALUES (?, ?, ?)",
                                [(k, json.dumps(v), now) for k, v in rows.items()])
                con.commit()
            except (sqlite3.Error, TypeError, ValueError) as e:
                log.warning("Health cache write failed: %s", e)


class _Conn:
    """A connection that is closed on exit, or None when sqlite is not usable (callers then act as on a miss)."""

    def __init__(self, cache: HealthCache):
        self.cache = cache
        self.con: sqlite3.Connection | None = None

    def __enter__(self):
        try:
            self.cache.db.parent.mkdir(parents=True, exist_ok=True)
            self.con = sqlite3.connect(self.cache.db, timeout=5)
            return self.con
        except (sqlite3.Error, OSError) as e:
            log.warning("Health cache unavailable: %s", e)
            return None

    def __exit__(self, *exc):
        if self.con is not None:
            self.con.close()
        return False


class NullCache:
    """Stands in when there is no database (tests, or a database that cannot be opened): everything is a miss."""

    def get_many(self, table: str, keys: Iterable[str]) -> dict[str, Any]:
        return {}

    def put_many(self, table: str, rows: dict[str, Any]) -> None:
        return None
