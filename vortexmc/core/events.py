"""Thread-safe pub/sub. The bridge subscribes one sink that forwards events to the UI."""
from __future__ import annotations

import logging
import threading
from typing import Any, Callable

log = logging.getLogger(__name__)

Handler = Callable[[str, Any], None]


class EventBus:
    def __init__(self) -> None:
        self._subs: list[tuple[str | None, Handler]] = []
        self._lock = threading.Lock()

    def subscribe(self, handler: Handler, name: str | None = None) -> Callable[[], None]:
        """Subscribe to one event name, or to all events when name is None."""
        entry = (name, handler)
        with self._lock:
            self._subs.append(entry)

        def unsubscribe() -> None:
            with self._lock:
                if entry in self._subs:
                    self._subs.remove(entry)
        return unsubscribe

    def emit(self, name: str, data: Any = None) -> None:
        with self._lock:
            targets = [h for n, h in self._subs if n is None or n == name]
        for handler in targets:
            try:
                handler(name, data)
            except Exception:  # a broken listener must never break the emitter
                log.exception("Event handler failed for %r", name)
