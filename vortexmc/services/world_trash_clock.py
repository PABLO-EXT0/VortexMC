"""Runs the world trash's tick while the launcher is open: every hour, or sooner when a purge or a day-ahead notice is
due (never more often than once a minute). The first tick happens at startup in GameServices.maintain."""
from __future__ import annotations

import logging
import threading
from typing import Callable

log = logging.getLogger(__name__)

HOUR, FLOOR = 3600.0, 60.0


def next_wait(next_event: float | None, now: float) -> float:
    if next_event is None:
        return HOUR
    return min(HOUR, max(FLOOR, next_event - now))


class WorldTrashClock:
    def __init__(self, tick: Callable[[], object], next_event: Callable[[], float | None], clock: Callable[[], float]):
        self.tick, self.next_event, self.clock = tick, next_event, clock
        self._stop, self._poke = threading.Event(), threading.Event()
        self._thread: threading.Thread | None = None

    def start(self) -> None:
        if self._thread is None:
            self._thread = threading.Thread(target=self._loop, name="world-trash", daemon=True)
            self._thread.start()

    def poke(self) -> None:
        """Settings changed (retention, cap): look again now."""
        self._poke.set()

    def stop(self) -> None:
        self._stop.set()
        self._poke.set()

    def _loop(self) -> None:
        while not self._stop.is_set():
            try:
                wait = next_wait(self.next_event(), self.clock())
            except Exception:
                log.exception("World trash schedule failed")
                wait = HOUR
            self._poke.wait(wait)
            poked = self._poke.is_set()
            self._poke.clear()
            if self._stop.is_set():
                return
            try:
                self.tick()
            except Exception:
                log.exception("World trash tick failed")
            if poked:
                continue
