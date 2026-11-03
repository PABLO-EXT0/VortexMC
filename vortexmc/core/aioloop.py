"""One background asyncio loop. Worker threads submit coroutines and block on the result."""
from __future__ import annotations

import asyncio
import threading
from typing import Any, Coroutine


class BackgroundLoop:
    def __init__(self) -> None:
        self._loop: asyncio.AbstractEventLoop | None = None
        self._lock = threading.Lock()

    def _ensure(self) -> asyncio.AbstractEventLoop:
        with self._lock:
            if self._loop is None:
                self._loop = asyncio.new_event_loop()
                threading.Thread(target=self._loop.run_forever, name="asyncio", daemon=True).start()
            return self._loop

    def run(self, coro: Coroutine[Any, Any, Any]) -> Any:
        """Run on the loop thread. Never call this from the loop thread itself."""
        return asyncio.run_coroutine_threadsafe(coro, self._ensure()).result()
