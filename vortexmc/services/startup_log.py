"""Start-up timings reported by the page: when it first painted, when it became usable, how long the splash was up.

Only these named numbers are kept (milliseconds since the window opened), the last 20 runs, in startup.json.
"""
from __future__ import annotations

import json
import logging
import os
from pathlib import Path

log = logging.getLogger(__name__)
KEYS = ("first_paint", "interactive", "splash_ms", "boot_ms", "hero_ms")
KEEP = 20


def clean(marks: object) -> dict:
    out: dict = {}
    if not isinstance(marks, dict):
        return out
    for key in KEYS:
        v = marks.get(key)
        if isinstance(v, (int, float)) and not isinstance(v, bool) and 0 <= v <= 600_000:
            out[key] = round(float(v), 1)
    if marks.get("kind") in ("cold", "warm"):
        out["kind"] = marks["kind"]
    if marks.get("splash") in (True, False):
        out["splash"] = marks["splash"]
    return out


def record(path: Path, marks: object) -> dict:
    row = clean(marks)
    if not row:
        return row
    log.info("Start-up: %s", " ".join(f"{k}={v}" for k, v in row.items()))
    try:
        rows = json.loads(path.read_text(encoding="utf-8")) if path.is_file() else []
        rows = [r for r in rows if isinstance(r, dict)][-(KEEP - 1):] + [row]
        tmp = path.with_suffix(".tmp")
        tmp.write_text(json.dumps(rows), encoding="utf-8")
        os.replace(tmp, path)
    except (OSError, ValueError):
        log.debug("Could not save start-up timings", exc_info=True)
    return row
