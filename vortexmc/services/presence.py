"""Discord Rich Presence: shows what you are playing, only when you turned it on.

Off by default. It talks to the Discord app on this machine (services/discord_ipc.py), never to the internet, and
announces VortexMC itself ("In the launcher") while it is open, and the game once one runs. "Minimal" shows just that you are
playing Minecraft; "Full" adds the instance name and version. Never sent: account name, server addresses, paths.
Anything the player or a modpack named (instance names) is cleaned before it leaves.
"""
from __future__ import annotations

import logging
import re
import threading
import time
from typing import Callable

from ..core.events import EventBus
from .discord_ipc import DiscordIPC, DiscordUnavailable

log = logging.getLogger(__name__)

CLIENT_ID = re.compile(r"^\d{17,20}\Z")
LOADERS = {"fabric": "Fabric", "quilt": "Quilt", "forge": "Forge", "neoforge": "NeoForge"}
ASSET = "vortexmc"          # the art asset key to upload in the Discord developer portal (README says how)
RETRY = (3, 5, 10)          # seconds between attempts while Discord is not running (a local socket: cheap to try)
CHECK = 15                  # seconds between liveness checks while connected, so a closed or restarted Discord is noticed
_UNSET = object()


def clean(text: object, limit: int = 128) -> str:
    """Printable, single-line text of at most `limit` characters; "" when too short to show (Discord wants 2+)."""
    out = re.sub(r"\s+", " ", "".join(c for c in str(text or "") if c.isprintable() or c.isspace())).strip()
    return out[:limit] if len(out) >= 2 else ""


def build_activity(detail: str, instance: dict | None, since: float) -> dict:
    activity: dict = {"timestamps": {"start": int(since)}, "assets": {"large_image": ASSET, "large_text": "VortexMC"}}
    if detail == "full" and instance:
        name = clean(instance.get("name"))
        if instance.get("type") == "horizon":
            where = f"Horizon · Minecraft {clean(instance.get('mc_version'), 32)}"
        else:
            loader = LOADERS.get(instance.get("loader") or "", "")
            where = f"{loader + ' · ' if loader else ''}Minecraft {clean(instance.get('mc_version'), 32)}"
        activity["details"] = clean(f"Playing {name}" if name else "Playing Minecraft")
        activity["state"] = clean(where)
    else:
        activity["details"] = "Playing Minecraft"
    return {k: v for k, v in activity.items() if v != ""}


class Presence:
    def __init__(self, bus: EventBus, settings: Callable[[], dict], client_id: Callable[[], str | None],
                 describe: Callable[[str], dict | None], factory: Callable[[str], DiscordIPC] = DiscordIPC,
                 clock: Callable[[], float] = time.time):
        self._bus, self._settings, self._client_id, self._describe = bus, settings, client_id, describe
        self._factory, self._clock = factory, clock
        self._opened = clock()                     # when the launcher started: the timer shown while no game runs
        self._playing: dict[str, float] = {}       # instance id -> when we saw it start running
        self._lock = threading.Lock()
        self._wake = threading.Event()
        self._stop = threading.Event()
        self._thread: threading.Thread | None = None
        self._ipc: DiscordIPC | None = None
        self._shown: object = _UNSET
        self._failures = 0
        self._state, self._message = "off", ""
        self._unsubscribe: Callable[[], None] | None = None

    # --- lifecycle -------------------------------------------------------
    def start(self) -> None:
        self._unsubscribe = self._bus.subscribe(self._on_game, "game")
        self._thread = threading.Thread(target=self._run, name="discord-presence", daemon=True)
        self._thread.start()

    def stop(self) -> None:
        if self._unsubscribe:
            self._unsubscribe()
        self._stop.set()
        self._wake.set()
        if self._thread:
            self._thread.join(timeout=3)
        self._drop(clear=True)

    def poke(self) -> None:
        """Settings changed: look again now."""
        self._failures = 0
        self._wake.set()

    def status(self) -> dict:
        cfg = self._settings()
        valid = bool(CLIENT_ID.match(self._client_id() or ""))
        state = "not_configured" if not valid else self._state if cfg["discord_rpc"] else "off"
        return {"configured": valid, "enabled": bool(cfg["discord_rpc"]), "state": state, "message": self._message}

    # --- events ----------------------------------------------------------
    def _on_game(self, _name: str, data: dict) -> None:
        iid = data.get("instance_id")
        if not isinstance(iid, str):
            return
        with self._lock:
            if data.get("state") == "running":
                self._playing.setdefault(iid, self._clock())
            else:
                self._playing.pop(iid, None)
        self._wake.set()

    def _wanted(self, detail: str) -> dict | None:
        with self._lock:
            if not self._playing:
                return {"timestamps": {"start": int(self._opened)}, "assets": {"large_image": ASSET, "large_text": "VortexMC"},
                        "details": "In the launcher"}
            iid, since = max(self._playing.items(), key=lambda kv: kv[1])
        try:
            instance = self._describe(iid)
        except Exception:   # an instance that vanished must not break presence
            instance = None
        return build_activity(detail, instance, since)

    # --- worker ----------------------------------------------------------
    def _set_state(self, state: str, message: str = "") -> None:
        if (state, message) != (self._state, self._message):
            self._state, self._message = state, message
            self._bus.emit("presence", self.status())

    def _drop(self, clear: bool = False) -> None:
        ipc, self._ipc, self._shown = self._ipc, None, _UNSET
        if ipc is None:
            return
        try:
            if clear:
                ipc.set_activity(None)
        except DiscordUnavailable:
            pass
        ipc.close()

    def _run(self) -> None:
        while not self._stop.is_set():
            delay = None
            try:
                delay = self._step()
            except Exception:
                log.exception("Discord presence failed")
                self._drop()
                delay = 60
            self._wake.wait(delay)
            self._wake.clear()

    def _step(self) -> float | None:
        cfg, cid = self._settings(), self._client_id() or ""
        if not cfg["discord_rpc"] or not CLIENT_ID.match(cid):
            self._drop(clear=True)
            self._set_state("off")
            return None
        want = self._wanted(cfg["discord_detail"])
        try:
            if self._ipc is None:
                self._ipc = self._factory(cid)
                self._ipc.connect()
                self._shown = _UNSET
            self._ipc.set_activity(want)   # also re-sent every CHECK seconds: it fails fast when Discord went away
            self._shown = want
        except DiscordUnavailable as e:
            self._drop()
            self._failures += 1
            self._set_state("unavailable", "Discord is not running, or is not reachable. Trying again.")
            log.info("Discord presence unavailable: %s", e)
            return RETRY[min(self._failures - 1, len(RETRY) - 1)]
        self._failures = 0
        self._set_state("connected")
        return CHECK
