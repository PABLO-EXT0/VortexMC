"""Windows refuses paths over 260 characters unless they carry the \\\\?\\ prefix. Some archives (Rust's standard library) go past it."""
from __future__ import annotations

import sys
from pathlib import Path

PREFIX = "\\\\?\\"


def extended(text: str) -> str:
    """The `\\\\?\\` form of an absolute Windows path string; anything already prefixed is returned as it is."""
    if text.startswith(PREFIX):
        return text
    if text.startswith("\\\\"):                  # a network share: \\server\share -> \\?\UNC\server\share
        return PREFIX + "UNC" + text[1:]
    return PREFIX + text


def long_path(path: Path) -> Path:
    """`path` made safe for deep trees on Windows; unchanged on other systems."""
    if sys.platform != "win32":
        return path
    return Path(extended(str(path.resolve())))
