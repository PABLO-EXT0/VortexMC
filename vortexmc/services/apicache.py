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

log = logging.getLogger(__name__)

KEEP_SECONDS = 30 * 24 * 3600


class ApiCache:
    def __init__(self, db: Path):
        self.db = Path(db)
        self._lock = threading.Lock()
        self._run("CREATE TABLE IF NOT EXISTS api_cache (key TEXT PRIMARY KEY, body TEXT NOT NULL, fetched REAL NOT NULL)")
        self._run("DELETE FROM api_cache WHERE fetched < ?", (time.time() - KEEP_SECONDS,))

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

    def put(self, key: str, value: Any) -> None:
        try:
            body = json.dumps(value)
        except (TypeError, ValueError):
            return
        self._run("INSERT OR REPLACE INTO api_cache (key, body, fetched) VALUES (?, ?, ?)", (key, body, time.time()))
