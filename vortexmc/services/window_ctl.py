"""Window behavior around the game: minimize while playing, close to the tray, tray menu actions.

The window object only needs minimize/restore/hide/show/destroy and an `events.closing` hook, so tests use a fake.
"""
from __future__ import annotations

import logging
import threading
from typing import Callable

from ..core.errors import ValidationError
from ..core.events import EventBus
from . import tray_win

log = logging.getLogger(__name__)
ACTIVE = ("preparing", "running")
FRAME_ACTIONS = ("minimize", "maximize", "close")


class WindowController:
    def __init__(self, bus: EventBus, settings: Callable[[], dict], tray, last_played: Callable[[], dict | None],
                 play: Callable[[str], None]):
        self._settings, self._tray, self._last, self._play = settings, tray, last_played, play
        self._window = None
        self._games: dict[str, str] = {}
        self._tucked = False          # we hid the window for a running game and owe the player its return
        self._quitting = False
        self._maximized = False       # only the drawn title bar asks; it starts from the saved window state
        self._lock = threading.Lock()
        bus.subscribe(self._on_game, "game")

    def attach(self, window) -> None:
        self._window = window
        window.events.closing += self._on_closing
        for name, value in (("maximized", True), ("restored", False)):
            hook = getattr(window.events, name, None)
            if hook is not None:
                hook += lambda v=value: self._mark_maximized(v)

    def _mark_maximized(self, value: bool) -> None:
        self._maximized = value

    def set_title(self, title: str) -> None:
        if self._window is not None:
            self._window.set_title(title)

    # --- window ----------------------------------------------------------
    def _hide(self) -> None:
        cfg = self._settings()
        if cfg["tray"] and self._tray.active:
            self._window.hide()
        else:
            self._window.minimize()

    def show(self) -> None:
        if self._window is None:
            return
        try:
            self._window.show()
            self._window.restore()
        except Exception:
            log.exception("Could not show the window")

    def quit(self) -> None:
        self._quitting = True
        if self._window is not None:
            try:
                self._window.destroy()
            except Exception:
                log.exception("Could not close the window")

    def frame_action(self, action: str) -> dict:
        """minimize | maximize (toggles) | close. A close goes through `closing`, so close-to-tray still applies."""
        if action not in FRAME_ACTIONS:
            raise ValidationError("Unknown window action.")
        if self._window is None:
            return {"maximized": False}
        if action == "minimize":
            self._window.minimize()
        elif action == "close":
            self._window.destroy()
        else:
            self._maximized = not self._maximized
            (self._window.maximize if self._maximized else self._window.restore)()
        return {"maximized": self._maximized}

    def frame_resize(self, width: int, height: int) -> bool:
        if self._window is None or self._maximized:
            return False
        self._window.resize(width, height)
        return True

    def _on_closing(self):
        """pywebview cancels the close when a handler returns False."""
        cfg = self._settings()
        if self._quitting or not (cfg["close_to_tray"] and cfg["tray"] and self._tray.active):
            return True
        self._window.hide()
        return False

    # --- game events -----------------------------------------------------
    def _on_game(self, _name: str, data: dict) -> None:
        iid, state = data.get("instance_id"), data.get("state")
        if self._window is None or not isinstance(iid, str):
            return
        with self._lock:
            before = any(s in ACTIVE for s in self._games.values())
            self._games[iid] = state
            if state not in ACTIVE:
                self._games.pop(iid, None)
            active = any(s in ACTIVE for s in self._games.values())
            tuck = state == "running" and self._settings()["minimize_on_launch"] and not self._tucked
            back = self._tucked and (state == "crashed" or (before and not active))
            if tuck:
                self._tucked = True
            elif back:
                self._tucked = False
        try:
            if tuck:
                self._hide()
            elif back:
                self.show()
        except Exception:
            log.exception("Window change failed")

    # --- tray ------------------------------------------------------------
    def tray_items(self) -> list[tuple[str, str]]:
        items = [("open", "Open VortexMC")]
        last = self._last()
        if last:
            items.append((f"play:{last['id']}", f"Play {tray_win.menu_label(last['name'])}"))
        return items + [("-", ""), ("quit", "Quit")]

    def tray_select(self, key: str) -> None:
        if key == "open":
            self.show()
        elif key == "quit":
            self.quit()
        elif key.startswith("play:"):
            threading.Thread(target=self._play_safely, args=(key[5:],), name="tray-play", daemon=True).start()

    def _play_safely(self, instance_id: str) -> None:
        try:
            self._play(instance_id)
        except Exception as e:   # the window may be hidden: the log is the only place to say why
            log.warning("Could not start the game from the tray: %s", e)
            self.show()
