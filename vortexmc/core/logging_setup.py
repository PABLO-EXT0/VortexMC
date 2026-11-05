"""Logging: rotating file + console + in-memory ring buffer for the UI log viewer. Every line is redacted (core/security)."""
from __future__ import annotations

import collections
import logging
import logging.handlers
import os
import sys
import threading
from pathlib import Path

from .security import RedactingFormatter

FORMAT = "%(asctime)s %(levelname)s %(name)s: %(message)s"


class RingBufferHandler(logging.Handler):
    def __init__(self, capacity: int = 1000):
        super().__init__()
        self._buf: collections.deque[str] = collections.deque(maxlen=capacity)
        self._buf_lock = threading.Lock()
        self.setFormatter(RedactingFormatter(FORMAT))

    def emit(self, record: logging.LogRecord) -> None:
        try:
            line = self.format(record)
        except Exception:
            return
        with self._buf_lock:
            self._buf.append(line)

    def tail(self, limit: int = 200) -> list[str]:
        with self._buf_lock:
            items = list(self._buf)
        return items[-limit:] if limit > 0 else []


def setup_logging(logs_dir: Path) -> RingBufferHandler:
    """Idempotent: replaces handlers installed by a previous call."""
    root = logging.getLogger()
    for h in list(root.handlers):
        if getattr(h, "_vortex", False):
            root.removeHandler(h)
            h.close()
    level = getattr(logging, os.environ.get("VORTEXMC_LOG", "INFO").upper(), logging.INFO)
    root.setLevel(level)
    logging.getLogger("httpx").setLevel(logging.WARNING)  # one line per asset would swamp the log

    ring = RingBufferHandler()
    handlers: list[logging.Handler] = [ring]
    if sys.stderr is not None:  # windowed PyInstaller builds have no stderr
        handlers.append(logging.StreamHandler(sys.stderr))
    try:
        handlers.append(logging.handlers.RotatingFileHandler(
            Path(logs_dir) / "launcher.log", maxBytes=1_000_000, backupCount=3, encoding="utf-8"))
    except OSError:
        pass  # console + ring buffer still work
    for h in handlers:
        h._vortex = True  # type: ignore[attr-defined]
        if h is not ring:
            h.setFormatter(RedactingFormatter(FORMAT))
        root.addHandler(h)
    return ring
