"""Repair for the launcher's sqlite files. They hold caches and a resumable queue, so a damaged one is set aside and
rebuilt: losing a cache costs a re-download, refusing to start would cost everything."""
from __future__ import annotations

import logging
import os
import sqlite3
import time
from pathlib import Path

log = logging.getLogger(__name__)
SIGNS = ("malformed", "not a database", "file is encrypted")


def is_corrupt(error: Exception) -> bool:
    return isinstance(error, sqlite3.DatabaseError) and any(s in str(error).lower() for s in SIGNS)


def set_aside(db: Path) -> None:
    """Move a damaged database out of the way (with its journal files) so the next connection starts empty."""
    log.warning("%s is damaged; starting a new one", Path(db).name)
    for suffix in ("", "-journal", "-wal", "-shm"):
        path = Path(f"{db}{suffix}")
        try:
            if path.exists():
                os.replace(path, f"{path}.bad-{int(time.time())}")
        except OSError as e:
            log.warning("Could not set %s aside: %s", path.name, e)
