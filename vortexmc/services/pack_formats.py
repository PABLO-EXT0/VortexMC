"""Which pack format a Minecraft version reads, and whether a pack's declared formats fit it.

The client jar's own `version.json` (`pack_version`) is the first source: it is Mojang's number for that exact version.
The table below only answers when the jar is not there yet. A version found in neither gives None, and None is silent: no
warning is better than a wrong one (snapshots, for example).
"""
from __future__ import annotations

import json
import re
import zipfile
from pathlib import Path
from typing import Callable

from ..core.errors import VortexError
from ..core.security import MAX_JAR_BYTES, open_jar, read_member
from .pack_meta import Declared

MAX_VERSION_JSON = 256 * 1024
FIRST_MINOR_FORMAT = 65          # 1.21.9 onward read min_format / max_format
FIRST_RANGE_FORMAT = 18          # 1.20.2 onward read supported_formats

# (first version, last version, format), newest last. Checked 2026-11-05 against the version.json of the 1.16.5, 1.20.2, 1.21.8,
# 1.21.11, 26.1, 26.2 and 26.3 clients and a published table.
TABLE = (((1, 6, 1), (1, 8, 9), 1), ((1, 9, 0), (1, 10, 2), 2), ((1, 11, 0), (1, 12, 2), 3), ((1, 13, 0), (1, 14, 4), 4),
         ((1, 15, 0), (1, 16, 1), 5), ((1, 16, 2), (1, 16, 5), 6), ((1, 17, 0), (1, 17, 1), 7), ((1, 18, 0), (1, 18, 2), 8),
         ((1, 19, 0), (1, 19, 2), 9), ((1, 19, 3), (1, 19, 3), 12), ((1, 19, 4), (1, 19, 4), 13), ((1, 20, 0), (1, 20, 1), 15),
         ((1, 20, 2), (1, 20, 2), 18), ((1, 20, 3), (1, 20, 4), 22), ((1, 20, 5), (1, 20, 6), 32), ((1, 21, 0), (1, 21, 1), 34),
         ((1, 21, 2), (1, 21, 3), 42), ((1, 21, 4), (1, 21, 4), 46), ((1, 21, 5), (1, 21, 5), 55), ((1, 21, 6), (1, 21, 6), 63),
         ((1, 21, 7), (1, 21, 8), 64), ((1, 21, 9), (1, 21, 10), 69), ((1, 21, 11), (1, 21, 11), 75), ((26, 1, 0), (26, 1, 2), 84),
         ((26, 2, 0), (26, 2, 99), 88), ((26, 3, 0), (26, 3, 99), 97))
MINORS = {97: 1}     # 26.3's jar says 97.1
RELEASE = re.compile(r"^(\d+)\.(\d+)(?:\.(\d+))?\Z")


def version_key(mc: str) -> tuple[int, int, int] | None:
    m = RELEASE.match(mc or "")
    return (int(m[1]), int(m[2]), int(m[3] or 0)) if m else None


def format_of_version(mc: str) -> tuple[int, int] | None:
    key = version_key(mc)
    if key is not None:
        for first, last, number in TABLE:
            if first <= key <= last:
                return number, MINORS.get(number, 0)
    return None


def uses_file_prefix(mc: str) -> bool:
    """Packs in options.txt are `file/<name>` since 1.13 and plain names before it."""
    key = version_key(mc)
    return key is None or key >= (1, 13, 0)


def format_in_jar(jar: Path) -> tuple[int, int] | None:
    """`pack_version` of the client's version.json: a number, {resource} or {resource_major, resource_minor}."""
    try:
        with open_jar(jar) as zf:
            data = json.loads(read_member(zf, "version.json", MAX_VERSION_JSON))
    except (VortexError, OSError, ValueError, zipfile.BadZipFile):   # a damaged jar only costs the warning
        return None
    value = data.get("pack_version") if isinstance(data, dict) else None
    if isinstance(value, int) and not isinstance(value, bool):
        return value, 0
    if isinstance(value, dict):
        for major, minor in (("resource_major", "resource_minor"), ("resource", "")):
            if isinstance(value.get(major), int):
                low = value.get(minor) if minor else 0
                return value[major], low if isinstance(low, int) else 0
    return None


class PackFormats:
    def __init__(self, jar_of: Callable[[str], Path]):
        self.jar_of = jar_of
        self._seen: dict[tuple, tuple[int, int] | None] = {}

    def of(self, mc: str) -> tuple[int, int] | None:
        jar = self.jar_of(mc)
        try:
            st = jar.stat()
        except OSError:
            return format_of_version(mc)
        if st.st_size > MAX_JAR_BYTES:
            return format_of_version(mc)
        key = (str(jar), st.st_size, st.st_mtime_ns)
        if key not in self._seen:
            self._seen[key] = format_in_jar(jar)
        return self._seen[key] or format_of_version(mc)


def fit(declared: Declared | None, current: tuple[int, int] | None) -> str:
    """ok | old (made for an older game) | new (made for a newer game) | unknown. The range the version itself reads decides."""
    if declared is None or current is None:
        return "unknown"
    span = declared.span(current[0], FIRST_MINOR_FORMAT, FIRST_RANGE_FORMAT)
    if span is None:
        return "unknown"
    low, high = span
    if current < low:
        return "new"
    return "old" if current > high else "ok"
