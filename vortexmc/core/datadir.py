"""Where VortexMC keeps its data, and the small pointer file that lets the player move it.

The pointer (`location.json`) always lives in the per-OS default folder, because that is the only place the launcher can
look before it knows where its data is. It holds one absolute path. A change takes effect at the next start; nothing is
moved. Only `config.json` is copied to a new folder that does not have one yet, so the settings chosen so far (and how
far the first-run setup got) come along. Everything read from the pointer file is untrusted: it must be an absolute path.
"""
from __future__ import annotations

import os
import shutil
import sys
import uuid
from pathlib import Path

from .errors import FileSystemError, ValidationError
from .fsutil import read_json, write_json

POINTER = "location.json"
SUBFOLDER = "VortexMC"
MAX_PATH = 1024


def read_pointer(base: Path) -> Path | None:
    data = read_json(Path(base) / POINTER)
    raw = data.get("path") if isinstance(data, dict) else None
    if not isinstance(raw, str) or not raw or len(raw) > MAX_PATH or "\0" in raw:
        return None
    path = Path(raw)
    return path if path.is_absolute() else None


def write_pointer(base: Path, target: Path) -> None:
    write_json(Path(base) / POINTER, {"version": 1, "path": str(target)})


def clear_pointer(base: Path) -> None:
    try:
        (Path(base) / POINTER).unlink()
    except FileNotFoundError:
        pass
    except OSError as e:
        raise FileSystemError(f"Could not reset the data folder setting: {e}") from e


def _probe_writable(folder: Path) -> None:
    probe = folder / f".vortex-write-test-{uuid.uuid4().hex[:8]}"
    try:
        folder.mkdir(parents=True, exist_ok=True)
        probe.write_bytes(b"ok")
        probe.unlink()
    except OSError as e:
        raise ValidationError(f"VortexMC cannot write to that folder: {e}") from e


def choose_target(picked: str | Path, current: Path) -> Path:
    """Turn a folder the player picked into the data folder to use. Raises ValidationError with a readable reason.

    A folder that already holds other files gets a `VortexMC` subfolder, so picking Documents never fills Documents.
    """
    try:
        path = Path(picked).expanduser().resolve()
    except (OSError, RuntimeError, ValueError) as e:
        raise ValidationError(f"That folder cannot be used: {e}") from e
    if not path.is_absolute() or path.parent == path:
        raise ValidationError("Pick a folder, not a whole drive.")
    if path.is_file():
        raise ValidationError("That is a file, not a folder.")
    if path.is_dir() and any(path.iterdir()) and not (path / "config.json").is_file():
        path = path / SUBFOLDER
    cur = current.resolve()
    if path == cur:
        raise ValidationError("That is already the data folder.")
    if cur in path.parents or path in cur.parents:
        raise ValidationError("Pick a folder outside the current data folder (and not one that contains it).")
    _probe_writable(path)
    return path


def carry_config(current: Path, target: Path) -> None:
    """Copy config.json to a target that has none, so the new folder starts with the settings made so far."""
    src, dst = Path(current) / "config.json", Path(target) / "config.json"
    if src.is_file() and not dst.exists():
        try:
            shutil.copy2(src, dst)
        except OSError as e:
            raise FileSystemError(f"Could not copy your settings to the new folder: {e}") from e


def os_default_dir() -> Path:
    if sys.platform == "win32":
        base = os.environ.get("APPDATA") or str(Path.home() / "AppData" / "Roaming")
        return Path(base) / "VortexMC"
    if sys.platform == "darwin":
        return Path.home() / "Library" / "Application Support" / "VortexMC"
    base = os.environ.get("XDG_DATA_HOME") or str(Path.home() / ".local" / "share")
    return Path(base) / "vortexmc"
