"""Small cross-platform helpers (with fallbacks instead of OS-specific assumptions)."""
from __future__ import annotations

import os
import subprocess
import sys
from pathlib import Path

from .errors import NotFoundError, VortexError


def open_path(path: Path) -> None:
    """Open a folder/file in the OS file manager."""
    path = Path(path)
    if not path.exists():
        raise NotFoundError(f"Folder does not exist: {path}")
    try:
        if sys.platform == "win32":
            os.startfile(str(path))  # type: ignore[attr-defined]
        elif sys.platform == "darwin":
            subprocess.Popen(["open", str(path)])
        else:
            subprocess.Popen(["xdg-open", str(path)], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    except OSError as e:
        raise VortexError(f"Could not open the folder automatically ({e}). Path: {path}") from e
