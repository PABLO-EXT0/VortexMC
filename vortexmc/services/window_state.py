"""Window size and position: restored at start, saved (debounced) as the window changes.

The saved spot is only used when it is still on a connected screen, so unplugging a monitor can never open the window
out of reach. The window only needs `events.{resized,moved,maximized,minimized,restored,closing}`, so tests use a fake.
"""
from __future__ import annotations

import logging
import threading
from typing import Iterable

from ..core.config import NO_POSITION

log = logging.getLogger(__name__)
SAVE_DELAY = 0.6       # seconds after the last change
GRAB_W, GRAB_H = 120, 48     # this much of the title bar must be on a screen


def _on_screen(x: int, y: int, s) -> bool:
    return s.x <= x and x + GRAB_W <= s.x + s.width and s.y <= y and y + GRAB_H <= s.y + s.height


def placement(saved: dict, screens: Iterable, min_size: tuple[int, int]) -> dict:
    """create_window arguments from the saved state. An unknown or unreachable spot leaves x/y to the OS."""
    screens = list(screens)
    width, height, x, y = saved["width"], saved["height"], saved["x"], saved["y"]
    known = NO_POSITION not in (x, y)
    home = next((s for s in screens if known and _on_screen(x, y, s)), None)
    fit = home or (screens[0] if screens else None)
    if fit is not None:
        width = max(min_size[0], min(width, fit.width))
        height = max(min_size[1], min(height, fit.height))
    out = {"width": width, "height": height, "maximized": bool(saved.get("maximized"))}
    if home is not None:
        out.update(x=x, y=y)
    return out


class WindowState:
    def __init__(self, config, delay: float = SAVE_DELAY):
        self._config, self._delay = config, delay
        self._pending: dict = {}
        self._timer: threading.Timer | None = None
        self._lock = threading.Lock()
        self._maximized = bool(config.get()["window"].get("maximized"))
        self._minimized = False

    def attach(self, window) -> None:
        events = window.events
        events.resized += self._resized
        events.moved += self._moved
        events.maximized += self._on_maximized
        events.minimized += self._on_minimized
        events.restored += self._on_restored
        events.closing += self.flush

    def _change(self, **patch) -> None:
        with self._lock:
            self._pending.update(patch)
            if self._timer:
                self._timer.cancel()
            self._timer = threading.Timer(self._delay, self.flush)
            self._timer.daemon = True
            self._timer.start()

    def _resized(self, width: int, height: int) -> None:
        if not (self._maximized or self._minimized):  # the normal size is what comes back after un-maximizing
            self._change(width=max(900, min(int(width), 10000)), height=max(600, min(int(height), 10000)))

    def _moved(self, x: int, y: int) -> None:
        if not (self._maximized or self._minimized) and -20000 <= x <= 20000 and -20000 <= y <= 20000:
            self._change(x=int(x), y=int(y))

    def _on_maximized(self) -> None:
        self._maximized = True
        self._change(maximized=True)

    def _on_minimized(self) -> None:
        self._minimized = True

    def _on_restored(self) -> None:
        if self._minimized:
            self._minimized = False
        else:
            self._maximized = False
            self._change(maximized=False)

    def flush(self) -> None:
        with self._lock:
            patch, self._pending = self._pending, {}
            if self._timer:
                self._timer.cancel()
                self._timer = None
        if patch:
            try:
                self._config.update({"window": patch})
            except Exception:
                log.exception("Could not save the window position")
