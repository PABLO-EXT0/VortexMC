"""Local audit log: one JSON line per delete, restore, purge or similar action. Never leaves the machine.

Entries hold a short action name, a kind, a display label and a size, never a secret and never an absolute path.
The file keeps the newest MAX_LINES entries. A log that cannot be written never breaks the action it records.
The Security page (M17) reads it with `tail`.
"""
from __future__ import annotations

import json
import logging
import threading
import time
from pathlib import Path
from typing import Any

log = logging.getLogger(__name__)

MAX_LINES = 2000
TRIM_AT = MAX_LINES + 200      # trim in batches so most writes are a plain append
FIELD_LIMIT = 160


def _clean(value: Any) -> Any:
    if isinstance(value, str):
        return value.replace("\n", " ").replace("\r", " ")[:FIELD_LIMIT]
    if isinstance(value, (int, float, bool)) or value is None:
        return value
    return str(value)[:FIELD_LIMIT]


class AuditLog:
    def __init__(self, path: Path):
        self.path = Path(path)
        self._lock = threading.Lock()
        self._lines = 0
        try:
            with open(self.path, "rb") as f:
                self._lines = sum(1 for _ in f)
        except OSError:
            pass

    def record(self, action: str, **fields: Any) -> None:
        entry = {"t": round(time.time(), 1), "action": _clean(action), **{k: _clean(v) for k, v in fields.items()}}
        line = json.dumps(entry, separators=(",", ":")) + "\n"
        with self._lock:
            try:
                self.path.parent.mkdir(parents=True, exist_ok=True)
                with open(self.path, "a", encoding="utf-8") as f:
                    f.write(line)
                self._lines += 1
                if self._lines > TRIM_AT:
                    self._trim()
            except OSError as e:
                log.warning("Could not write the audit log: %s", e)

    def _trim(self) -> None:
        try:
            lines = self.path.read_text(encoding="utf-8").splitlines()[-MAX_LINES:]
            tmp = self.path.with_name(self.path.name + ".tmp")
            tmp.write_text("\n".join(lines) + "\n", encoding="utf-8")
            tmp.replace(self.path)
            self._lines = len(lines)
        except OSError as e:
            log.warning("Could not trim the audit log: %s", e)

    def tail(self, limit: int = 100) -> list[dict]:
        """Newest first. Lines that are not valid JSON are skipped."""
        with self._lock:
            try:
                lines = self.path.read_text(encoding="utf-8").splitlines()[-max(1, limit):]
            except OSError:
                return []
        out = []
        for line in reversed(lines):
            try:
                item = json.loads(line)
            except ValueError:
                continue
            if isinstance(item, dict):
                out.append(item)
        return out

    def clear(self) -> int:
        """Remove every entry. Returns how many there were."""
        with self._lock:
            n = self._lines
            try:
                self.path.unlink(missing_ok=True)
            except OSError as e:
                log.warning("Could not clear the audit log: %s", e)
                return 0
            self._lines = 0
            return n
