"""Small cross-platform helpers (with fallbacks instead of OS-specific assumptions)."""
from __future__ import annotations

import os
import subprocess
import sys
import webbrowser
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


def open_url(url: str) -> None:
    """Open a web page in the player's own browser."""
    try:
        opened = webbrowser.open(url)
    except webbrowser.Error as e:
        raise VortexError(f"Could not open the browser ({e}). Go to {url}") from e
    if not opened:
        raise VortexError(f"Could not open the browser. Go to {url}")
