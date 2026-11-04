"""Taskbar / dock progress for running downloads and installs.

Follows the task events: the mean of every running task that reports progress, indeterminate when tasks run without
a number, a short red flash when the last task failed, nothing otherwise. Launch tasks (they carry a `step`) are left
out: starting the game is not a download. The backend is per OS and optional: with none, `status()` says so and the
in-app Downloads pill plus the window title carry the progress (`title` is what the window controller shows).
"""
from __future__ import annotations

import logging
import sys
import threading
from typing import Callable

from ..core.events import EventBus

log = logging.getLogger(__name__)
ERROR_FLASH = 4.0


def make_backend():
    if sys.platform == "win32":
        from .taskbar_win import WinTaskbar
        return WinTaskbar()
    if sys.platform == "darwin":
        from .taskbar_mac import MacTaskbar
        return MacTaskbar()
    from .taskbar_linux import LinuxTaskbar
    return LinuxTaskbar()


class Taskbar:
    def __init__(self, bus: EventBus, backend=None, set_title: Callable[[str], None] | None = None):
        self.backend = backend if backend is not None else make_backend()
        self._set_title = set_title
        self._tasks: dict[str, dict] = {}
        self._lock = threading.Lock()
        self._timer: threading.Timer | None = None
        self.last: tuple[str, float] = ("none", 0.0)
        bus.subscribe(self._on_task, "task")

    def start(self, window) -> None:
        try:
            self.backend.start(window)
        except Exception:
            log.exception("Taskbar progress could not start")

    def stop(self) -> None:
        if self._timer:
            self._timer.cancel()
        try:
            self.backend.stop()
        except Exception:
            log.exception("Taskbar progress could not stop")

    def status(self) -> dict:
        return {"backend": getattr(self.backend, "name", ""), "active": bool(getattr(self.backend, "active", False)),
                "state": self.last[0], "fraction": self.last[1]}

    def _on_task(self, _name: str, t: dict) -> None:
        if not isinstance(t, dict) or t.get("step"):
            return
        with self._lock:
            self._tasks[t["id"]] = t
            running = [x for x in self._tasks.values() if x["state"] == "running"]
            failed = [x for x in self._tasks.values() if x["state"] == "error"]
            for k in [k for k, x in self._tasks.items() if x["state"] != "running"]:
                self._tasks.pop(k)
            state, fraction = self.compute(running, bool(failed) and not running)
        self._apply(state, fraction)
        if state == "error":
            if self._timer:
                self._timer.cancel()
            self._timer = threading.Timer(ERROR_FLASH, lambda: self._apply("none", 0.0))
            self._timer.daemon = True
            self._timer.start()

    @staticmethod
    def compute(running: list[dict], failed: bool) -> tuple[str, float]:
        if running:
            known = [x["progress"] for x in running if x.get("progress") is not None]
            return ("normal", sum(known) / len(known)) if known else ("indeterminate", 0.0)
        return ("error", 1.0) if failed else ("none", 0.0)

    def _apply(self, state: str, fraction: float) -> None:
        self.last = (state, fraction)
        try:
            self.backend.set(state, fraction)
        except Exception:
            log.exception("Taskbar progress failed")
        if self._set_title:
            try:
                self._set_title(f"{int(fraction * 100)}% · VortexMC" if state == "normal" else "VortexMC")
            except Exception:
                log.debug("Could not set the window title", exc_info=True)
