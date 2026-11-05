"""File helpers shared by services: atomic writes, JSON with a last-good copy, contained paths, readable OS errors."""
from __future__ import annotations

import json
import logging
import os
import shutil
import time
import uuid
from pathlib import Path
from typing import Any

from .errors import FileSystemError, ValidationError

log = logging.getLogger(__name__)
BACKUP = ".bak"
REPLACE_TRIES = 5


def _temp(path: Path) -> Path:
    """A name of its own for every writer, so two threads saving one file can never mix their bytes."""
    return path.with_name(f"{path.name}.{uuid.uuid4().hex[:8]}.tmp")


def replace_file(src: Path, dst: Path) -> None:
    """os.replace, waiting out the moment an antivirus or indexer holds a new file open on Windows."""
    for attempt in range(REPLACE_TRIES):
        try:
            os.replace(src, dst)
            return
        except PermissionError:
            if attempt == REPLACE_TRIES - 1 or os.name != "nt":
                raise
            time.sleep(0.1 * (attempt + 1))


def _commit(fd: int, data: bytes, tmp: Path, path: Path) -> None:
    """Write, push to disk, then swap in one step: a crash leaves the old file or the new one, never half of either."""
    with os.fdopen(fd, "wb") as out:
        out.write(data)
        out.flush()
        os.fsync(out.fileno())
    replace_file(tmp, path)


def write_bytes(path: Path, data: bytes, mode: int = 0o666) -> None:
    tmp = _temp(path)
    try:
        path.parent.mkdir(parents=True, exist_ok=True)
        _commit(os.open(tmp, os.O_WRONLY | os.O_CREAT | os.O_EXCL | getattr(os, "O_BINARY", 0), mode), data, tmp, path)
    except OSError as e:
        tmp.unlink(missing_ok=True)
        raise FileSystemError(f"Could not save {path.name}: {e}") from e


def write_private(path: Path, data: bytes) -> None:
    """Like write_bytes, but only the current user can read it, from the first byte (POSIX modes)."""
    write_bytes(path, data, 0o600)


def write_json(path: Path, data: Any, *, backup: bool = False) -> None:
    """Atomic. With `backup`, the file being replaced is kept as <name>.bak for `read_json_backup`."""
    if backup and read_json(path) is not None:     # a damaged file must never overwrite the last good copy
        try:
            shutil.copyfile(path, path.with_name(path.name + BACKUP))
        except OSError as e:
            log.warning("Could not keep a backup of %s: %s", path.name, e)
    write_bytes(path, json.dumps(data, indent=2).encode("utf-8"))


def read_json(path: Path) -> Any:
    """Parsed JSON, or None if the file is missing or unreadable."""
    try:
        return json.loads(path.read_text(encoding="utf-8"))
    except (OSError, ValueError):
        return None


def read_json_backup(path: Path) -> Any:
    """Like read_json, but a damaged or missing file falls back to its .bak copy, which is then put back in place."""
    data = read_json(path)
    if data is not None:
        return data
    saved = read_json(path.with_name(path.name + BACKUP))
    if saved is not None:
        log.warning("%s was unreadable; restored the last good copy", path.name)
        try:
            write_json(path, saved)
        except FileSystemError as e:
            log.warning("Could not put %s back: %s", path.name, e)
    return saved


def inside(root: Path, relative: str) -> Path:
    """Join a path taken from downloaded metadata, refusing anything that escapes root, also through a link."""
    rel = str(relative).replace("\\", "/")
    parts = rel.split("/")
    if not rel or rel.startswith("/") or ".." in parts or ":" in parts[0]:
        raise ValidationError(f"Unsafe path in metadata: {relative}")
    path = root.joinpath(*parts)
    try:
        contained = path.resolve().is_relative_to(root.resolve())
    except (OSError, RuntimeError):
        contained = False
    if not contained:
        raise ValidationError(f"Unsafe path in metadata: {relative}")
    return path
