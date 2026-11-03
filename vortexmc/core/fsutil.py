"""File helpers shared by services: atomic JSON, contained paths, readable OS errors."""
from __future__ import annotations

import json
import os
from pathlib import Path
from typing import Any

from .errors import FileSystemError, ValidationError


def write_bytes(path: Path, data: bytes) -> None:
    tmp = path.with_name(path.name + ".tmp")
    try:
        path.parent.mkdir(parents=True, exist_ok=True)
        tmp.write_bytes(data)
        os.replace(tmp, path)
    except OSError as e:
        raise FileSystemError(f"Could not save {path.name}: {e}") from e


def write_private(path: Path, data: bytes) -> None:
    """Like write_bytes, but only the current user can read it, from the first byte (POSIX modes)."""
    tmp = path.with_name(path.name + ".tmp")
    try:
        path.parent.mkdir(parents=True, exist_ok=True)
        fd = os.open(tmp, os.O_WRONLY | os.O_CREAT | os.O_TRUNC, 0o600)
        with os.fdopen(fd, "wb") as out:
            out.write(data)
        os.replace(tmp, path)
    except OSError as e:
        raise FileSystemError(f"Could not save {path.name}: {e}") from e


def write_json(path: Path, data: Any) -> None:
    write_bytes(path, json.dumps(data, indent=2).encode("utf-8"))


def read_json(path: Path) -> Any:
    """Parsed JSON, or None if the file is missing or unreadable."""
    try:
        return json.loads(path.read_text(encoding="utf-8"))
    except (OSError, ValueError):
        return None


def inside(root: Path, relative: str) -> Path:
    """Join a path taken from downloaded metadata, refusing anything that escapes root."""
    rel = str(relative).replace("\\", "/")
    parts = rel.split("/")
    if not rel or rel.startswith("/") or ".." in parts or ":" in parts[0]:
        raise ValidationError(f"Unsafe path in metadata: {relative}")
    return root.joinpath(*parts)
