"""Where the cursor is on the screen, for the optional "Track cursor outside window".

Windows: GetCursorPos through ctypes. X11: python-xlib when it happens to be installed (it is not a dependency).
Wayland and macOS: there is no safe unprivileged way, so the feature reports itself unavailable and the setting stays hidden.
"""
from __future__ import annotations

import os
import sys
from collections.abc import Callable
from typing import Any

Reader = Callable[[], "tuple[int, int] | None"]


def _windows() -> Reader | None:
    try:
        import ctypes
        from ctypes import wintypes
        user32 = ctypes.windll.user32
    except (ImportError, AttributeError, OSError):
        return None

    def read() -> tuple[int, int] | None:
        point = wintypes.POINT()
        return (point.x, point.y) if user32.GetCursorPos(ctypes.byref(point)) else None
    return read


def _x11() -> Reader | None:
    if os.environ.get("WAYLAND_DISPLAY") or not os.environ.get("DISPLAY"):
        return None
    try:
        from Xlib import display
        root = display.Display().screen().root
    except Exception:  # noqa: BLE001  python-xlib missing, or no reachable X server: both simply mean "not here"
        return None

    def read() -> tuple[int, int] | None:
        try:
            pointer = root.query_pointer()
        except Exception:  # noqa: BLE001  the X connection went away
            return None
        return (pointer.root_x, pointer.root_y)
    return read


class CursorPosition:
    """One reader for the run, picked lazily: probing X opens a connection, and most players never turn this on."""

    def __init__(self, platform: str = sys.platform, windows=_windows, x11=_x11):
        self._platform, self._windows, self._x11 = platform, windows, x11
        self._reader: Reader | None = None
        self._probed = False

    def _get(self) -> Reader | None:
        if not self._probed:
            self._probed = True
            if self._platform == "win32":
                self._reader = self._windows()
            elif self._platform.startswith("linux"):
                self._reader = self._x11()
        return self._reader

    def support(self) -> dict[str, Any]:
        return {"supported": self._get() is not None}

    def read(self) -> dict[str, int] | None:
        reader = self._get()
        found = reader() if reader else None
        return {"x": found[0], "y": found[1]} if found else None
