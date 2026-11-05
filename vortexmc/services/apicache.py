"""Small sqlite cache for web API answers: fresh within a TTL, a stale copy stands in when offline.

The cache can never break a feature: every sqlite error is logged and treated as a miss.
"""
from __future__ import annotations

import json
import logging
import sqlite3
import threading
import time
from pathlib import Path
from typing import Any

from ..core.sqlitefix import is_corrupt, set_aside

log = logging.getLogger(__name__)

KEEP_SECONDS = 30 * 24 * 3600


class ApiCache:
    def __init__(self, db: Path):
        self.db = Path(db)
        self._lock = threading.Lock()
        self._create()
        try:   # older databases have no ETag column
            if self._run("SELECT COUNT(*) FROM pragma_table_info('api_cache') WHERE name='etag'", fetch=True) == (0,):
                self._run("ALTER TABLE api_cache ADD COLUMN etag TEXT")
        except Exception:
            log.warning("API cache could not add its ETag column", exc_info=True)
        self._run("DELETE FROM api_cache WHERE fetched < ?", (time.time() - KEEP_SECONDS,))

    def _create(self) -> None:
        try:
            con = sqlite3.connect(self.db, timeout=5)
            try:
                con.execute("CREATE TABLE IF NOT EXISTS api_cache (key TEXT PRIMARY KEY, body TEXT NOT NULL, fetched REAL NOT NULL, etag TEXT)")
                con.commit()
            finally:
                con.close()
        except sqlite3.DatabaseError as e:
            if is_corrupt(e):
                set_aside(self.db)
                self._create()
            else:
                log.warning("API cache unavailable: %s", e)
        except OSError as e:
            log.warning("API cache unavailable: %s", e)

    def _run(self, sql: str, args: tuple = (), fetch: bool = False):
        with self._lock:
            try:
                self.db.parent.mkdir(parents=True, exist_ok=True)
                con = sqlite3.connect(self.db, timeout=5)
                try:
                    cursor = con.execute(sql, args)
                    row = cursor.fetchone() if fetch else None
                    con.commit()
                    return row
                finally:
                    con.close()
            except (sqlite3.Error, OSError) as e:
                log.warning("API cache unavailable: %s", e)
                if is_corrupt(e):
                    set_aside(self.db)
                    self._create()
                return None

    def get(self, key: str, ttl: float) -> tuple[Any, bool] | None:
        """(value, fresh) or None. A stale value is still returned so callers can use it offline."""
        row = self._run("SELECT body, fetched FROM api_cache WHERE key = ?", (key,), fetch=True)
        if not row:
            return None
        try:
            return json.loads(row[0]), time.time() - row[1] <= ttl
        except ValueError:
            return None

    def put(self, key: str, value: Any, etag: str | None = None) -> None:
        try:
            body = json.dumps(value)
        except (TypeError, ValueError):
            return
        self._run("INSERT OR REPLACE INTO api_cache (key, body, fetched, etag) VALUES (?, ?, ?, ?)",
                  (key, body, time.time(), etag))

    def etag(self, key: str) -> str | None:
        row = self._run("SELECT etag FROM api_cache WHERE key = ?", (key,), fetch=True)
        return row[0] if row and row[0] else None

    def touch(self, key: str) -> None:
        """The server said the cached copy is still current (304): it is fresh again."""
        self._run("UPDATE api_cache SET fetched = ? WHERE key = ?", (time.time(), key))
