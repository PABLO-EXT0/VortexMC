"""Small cross-platform helpers (with fallbacks instead of OS-specific assumptions)."""
from __future__ import annotations

import functools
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


@functools.lru_cache(maxsize=1)
def total_memory_mb() -> int | None:
    """Physical RAM in MB, or None when the system will not say (callers then skip memory checks)."""
    try:
        if sys.platform == "win32":
            import ctypes

            class Status(ctypes.Structure):
                _fields_ = [("length", ctypes.c_ulong), ("load", ctypes.c_ulong), ("total", ctypes.c_ulonglong),
                            ("avail", ctypes.c_ulonglong), ("page_total", ctypes.c_ulonglong), ("page_avail", ctypes.c_ulonglong),
                            ("virt_total", ctypes.c_ulonglong), ("virt_avail", ctypes.c_ulonglong), ("ext", ctypes.c_ulonglong)]
            status = Status()
            status.length = ctypes.sizeof(status)
            ctypes.windll.kernel32.GlobalMemoryStatusEx(ctypes.byref(status))  # type: ignore[attr-defined]
            return int(status.total // (1024 * 1024)) or None
        if sys.platform == "darwin":
            out = subprocess.run(["sysctl", "-n", "hw.memsize"], capture_output=True, text=True, timeout=3).stdout
            return int(out.strip()) // (1024 * 1024)
        for line in Path("/proc/meminfo").read_text().splitlines():
            if line.startswith("MemTotal:"):
                return int(line.split()[1]) // 1024
    except (OSError, ValueError, subprocess.SubprocessError, AttributeError):
        return None
    return None
