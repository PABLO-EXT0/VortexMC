"""The persistent download queue (sqlite): what was being downloaded, so a crash or reboot loses nothing.

Rows hold url, destination (relative to the data folder), expected size and hash, state, bytes done, ETag and an owner
label. The partial files themselves live only in the staging folder. Never stored: tokens, headers, absolute paths.

The database is NOT trusted. `resumable()` re-checks every row before it becomes a download again: https and the host
allowlist for the URL, `safe_join` for the destination (only under RESUME_BASES), sane size and hash. A row that fails
is deleted and written to the audit log. Rows that cannot be finished on their own (no hash, or a destination outside
RESUME_BASES such as a mod in an instance) stay listed as `rerun`: starting the same install again finishes them,
reusing the staged partial file.
"""
from __future__ import annotations

import logging
import sqlite3
import threading
import time
import uuid
from pathlib import Path
from typing import Any, Callable, Iterable

from ..core.audit import AuditLog
from ..core.security import safe_join, safe_relative
from ..core.sqlitefix import is_corrupt, set_aside
from .download_hosts import url_allowed

log = logging.getLogger(__name__)

RESUME_BASES = ("shared", "runtimes")     # game files and Java: complete in themselves, safe to finish unattended
MAX_SIZE = 40 * 1024 ** 3
STATES = ("queued", "active", "paused", "error", "interrupted")
HASH_LEN = {"sha1": 40, "sha256": 64, "sha512": 128}
KEEP_SECONDS = 14 * 86400
SCHEMA = """CREATE TABLE IF NOT EXISTS downloads (
    dest TEXT PRIMARY KEY, url TEXT NOT NULL, size INTEGER, algo TEXT, digest TEXT, state TEXT NOT NULL,
    bytes_done INTEGER NOT NULL DEFAULT 0, etag TEXT, owner TEXT, grp TEXT, error TEXT,
    created REAL NOT NULL, updated REAL NOT NULL)"""


class DownloadQueue:
    def __init__(self, db: Path, root: Path, audit: AuditLog | None = None,
                 host_ok: Callable[[object], bool] = url_allowed):
        self.db, self.root, self.audit, self.host_ok = Path(db), Path(root), audit, host_ok
        self._lock = threading.Lock()
        self._ok = True
        self._run(SCHEMA)
        self._run("DELETE FROM downloads WHERE updated < ?", (time.time() - KEEP_SECONDS,))

    # --- sqlite, one short connection per call: a broken database must never break a download ---
    def _run(self, sql: str, args: tuple = (), *, many: Iterable | None = None, fetch: bool = False) -> list[tuple]:
        with self._lock:
            try:
                self.db.parent.mkdir(parents=True, exist_ok=True)
                con = sqlite3.connect(self.db, timeout=5)
                try:
                    if many is not None:
                        con.executemany(sql, many)
                    cur = con.execute(sql, args) if many is None else None
                    rows = cur.fetchall() if (fetch and cur is not None) else []
                    con.commit()
                    return rows
                finally:
                    con.close()
            except (sqlite3.Error, OSError) as e:
                if is_corrupt(e):     # partial files stay in staging; a re-run of the install picks them up
                    set_aside(self.db)
                    con = sqlite3.connect(self.db, timeout=5)
                    try:
                        con.execute(SCHEMA)
                        con.commit()
                    finally:
                        con.close()
                    return []
                if self._ok:
                    log.warning("The download queue is unavailable: %s", e)
                self._ok = False
                return []

    # --- recording ---
    def rel(self, dest: Path) -> str | None:
        """`dest` relative to the data folder, or None when it lies outside (then it is simply not remembered)."""
        try:
            return dest.resolve().relative_to(self.root.resolve()).as_posix()
        except (OSError, ValueError):
            return None

    def track(self, items: list[Any], owner: str, group: str | None = None) -> str:
        """Remember `items` (downloader Items) as queued. Returns the group id."""
        group, now, rows = group or uuid.uuid4().hex[:10], time.time(), []
        for i in items:
            rel = self.rel(i.dest)
            if rel is None:
                continue
            algo, digest = next(((a, d) for a, d in (("sha512", i.sha512), ("sha256", i.sha256), ("sha1", i.sha1)) if d), (None, None))
            rows.append((rel, i.url, i.size, algo, digest, "queued", 0, None, owner[:80], group, None, now, now))
        if rows:
            # A file already remembered keeps its ETag (the partial copy belongs to it) unless its URL changed.
            self._run("""INSERT INTO downloads VALUES (?,?,?,?,?,?,?,?,?,?,?,?,?) ON CONFLICT(dest) DO UPDATE SET
                url=excluded.url, size=excluded.size, algo=excluded.algo, digest=excluded.digest, state='queued',
                owner=excluded.owner, grp=excluded.grp, error=NULL, updated=excluded.updated,
                etag=CASE WHEN downloads.url = excluded.url THEN downloads.etag ELSE NULL END""", many=rows)
        return group

    def etag(self, dest: Path) -> str | None:
        rel = self.rel(dest)
        rows = self._run("SELECT etag FROM downloads WHERE dest=?", (rel,), fetch=True) if rel else []
        return rows[0][0] if rows and rows[0][0] else None

    def progress(self, dest: Path, done: int, etag: str | None = None, state: str = "active") -> None:
        rel = self.rel(dest)
        if rel:
            self._run("UPDATE downloads SET bytes_done=?, state=?, etag=COALESCE(?, etag), updated=? WHERE dest=?",
                      (int(done), state, etag, time.time(), rel))

    def finish(self, dest: Path) -> None:
        rel = self.rel(dest)
        if rel:
            self._run("DELETE FROM downloads WHERE dest=?", (rel,))

    def fail(self, dest: Path, message: str) -> None:
        rel = self.rel(dest)
        if rel:
            self._run("UPDATE downloads SET state='error', error=?, updated=? WHERE dest=?", (message[:200], time.time(), rel))

    def settle_group(self, group: str, state: str) -> None:
        """A run ended early: its unfinished rows become `paused` (kept) or are removed (`gone`, a real cancel)."""
        if state == "gone":
            self._run("DELETE FROM downloads WHERE grp=? AND state != 'error'", (group,))
        else:
            self._run("UPDATE downloads SET state=?, updated=? WHERE grp=? AND state IN ('queued','active')",
                      (state, time.time(), group))

    def interrupt_all(self) -> int:
        """At startup: whatever was still queued or active belonged to a process that is gone."""
        before = self._run("SELECT COUNT(*) FROM downloads WHERE state IN ('queued','active')", fetch=True)
        self._run("UPDATE downloads SET state='interrupted', updated=? WHERE state IN ('queued','active')", (time.time(),))
        return int(before[0][0]) if before else 0

    def forget(self, group: str | None = None) -> None:
        if group:
            self._run("DELETE FROM downloads WHERE grp=?", (group,))
        else:
            self._run("DELETE FROM downloads")

    # --- reading ---
    def _validate(self, row: tuple) -> dict | None:
        """A checked row as a dict, or None when it must not be trusted."""
        dest, url, size, algo, digest, state, done, etag, owner, grp, error, created, updated = row
        try:
            rel = safe_relative(dest)
            path = safe_join(self.root, rel)
        except Exception:
            return None
        if not self.host_ok(url) or state not in STATES or len(str(url)) > 2048:
            return None
        if size is not None and not (isinstance(size, int) and 0 <= size <= MAX_SIZE):
            return None
        if (algo or digest) and not (algo in HASH_LEN and isinstance(digest, str) and len(digest) == HASH_LEN[algo]
                                     and all(c in "0123456789abcdef" for c in digest)):
            return None
        auto = rel.split("/")[0] in RESUME_BASES and bool(digest)
        return {"dest": rel, "path": path, "url": url, "size": size, "algo": algo, "digest": digest, "state": state,
                "bytes_done": int(done or 0), "etag": etag, "owner": str(owner or ""), "group": str(grp or ""),
                "error": str(error or ""), "resumable": auto, "updated": updated}

    def rows(self) -> list[dict]:
        """Every remembered download that passes the checks. Rows that fail are deleted (and audited)."""
        out = []
        for row in self._run("SELECT * FROM downloads ORDER BY created", fetch=True):
            checked = self._validate(row)
            if checked:
                out.append(checked)
                continue
            self._run("DELETE FROM downloads WHERE dest=?", (row[0],))
            log.warning("Dropped a download queue entry that failed its checks")
            if self.audit:
                self.audit.record("queue_reject", reason="entry failed validation", owner=str(row[8] or ""))
        return out

    def groups(self) -> list[dict]:
        """Rows grouped for the Downloads panel: one line per install, with its failed files listed."""
        by: dict[str, dict] = {}
        for r in self.rows():
            g = by.setdefault(r["group"], {"group": r["group"], "owner": r["owner"], "files": 0, "bytes_done": 0,
                                           "bytes_total": 0, "states": set(), "errors": [], "resumable": True})
            g["files"] += 1
            g["bytes_done"] += r["bytes_done"]
            g["bytes_total"] += r["size"] or 0
            g["states"].add(r["state"])
            g["resumable"] = g["resumable"] and r["resumable"]
            if r["state"] == "error" and len(g["errors"]) < 20:
                g["errors"].append({"name": Path(r["dest"]).name, "error": r["error"]})
        out = []
        for g in by.values():
            s = g.pop("states")
            g["state"] = ("active" if "active" in s or "queued" in s else "error" if "error" in s
                          else "paused" if "paused" in s else "interrupted")
            out.append(g)
        return out

    def resumable(self, group: str | None = None, *, include: tuple[str, ...] = ("interrupted", "paused", "error")) -> list[dict]:
        return [r for r in self.rows() if r["resumable"] and r["state"] in include and (group is None or r["group"] == group)]
