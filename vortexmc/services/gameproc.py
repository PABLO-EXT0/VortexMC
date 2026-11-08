"""A running game: the process, its console buffer, and events to the UI."""
from __future__ import annotations

import logging
import subprocess
import sys
import threading
import time
from collections import deque
from pathlib import Path
from typing import Callable

from ..core.errors import VortexError
from ..core.events import EventBus
from ..core.proc import child_env, stop_tree
from .logparse import Line, LogParser

log = logging.getLogger(__name__)

KEEP_LINES = 5000
MAX_LINE = 8000
FLUSH_EVERY = 0.15
STOP_WAIT = 6.0


def spawn_flags() -> dict:
    """Its own process group, so it can be stopped with its children, and never a console window."""
    if sys.platform == "win32":
        return {"creationflags": subprocess.CREATE_NO_WINDOW | subprocess.CREATE_NEW_PROCESS_GROUP}  # type: ignore[attr-defined]
    return {"start_new_session": True}


class GameSession:
    """Starts as 'preparing'; `attach` adds the process. State: preparing|running|stopped|crashed."""

    def __init__(self, instance_id: str, bus: EventBus, on_exit: Callable[[float], None]):
        self.instance_id = instance_id
        self.state = "preparing"
        self.exit_code: int | None = None
        self.task_id: str | None = None
        self.started = time.time()
        self._bus, self._on_exit = bus, on_exit
        self._proc: subprocess.Popen | None = None
        self._stop_requested = False
        self._lock = threading.Lock()
        self._lines: deque[dict] = deque(maxlen=KEEP_LINES)
        self._pending: list[dict] = []
        self._seq = 0
        self._reading = threading.Event()
        self._ended = threading.Event()
        self.exit_hint: Callable[[int], str | None] = lambda code: None
        self.on_finish: Callable[[int, bool, list[str]], None] | None = None   # (exit code, crashed, console text)
        self.secrets: list[str] = []  # masked in everything the console shows or exports
        self.on_end: Callable[[], None] | None = None   # runs once when the session is over (stopped, crashed or cancelled)

    def note(self, text: str, level: str = "INFO") -> None:
        """A launcher message in the console."""
        self._add(Line(level, f"[VortexMC] {text}"))
        self._flush()

    def _add(self, line: Line) -> None:
        with self._lock:
            self._seq += 1
            text = line.text
            for secret in self.secrets:
                text = text.replace(secret, "***")
            entry = {"seq": self._seq, "level": line.level, "text": text[:MAX_LINE]}
            self._lines.append(entry)
            self._pending.append(entry)

    def _flush(self) -> None:
        with self._lock:
            batch, self._pending = self._pending, []
        if batch:
            self._bus.emit("console", {"instance_id": self.instance_id, "lines": batch})

    def _set_state(self, state: str) -> None:
        self.state = state
        if state in ("stopped", "crashed") and self.on_end is not None:
            end, self.on_end = self.on_end, None
            try:
                end()
            except Exception:
                log.exception("End-of-session hook failed")
        self._bus.emit("game", self.to_dict())
        if state in ("stopped", "crashed"):
            self._ended.set()

    def to_dict(self) -> dict:
        return {"instance_id": self.instance_id, "state": self.state, "exit_code": self.exit_code,
                "task_id": self.task_id, "pid": self._proc.pid if self._proc else None, "started": self.started}

    def lines(self, after: int = 0) -> list[dict]:
        with self._lock:
            return [e for e in self._lines if e["seq"] > after]

    def attach(self, command: list[str], cwd: Path, stdin: bytes | None = None, env: dict[str, str] | None = None) -> None:
        """stdin, when given, is written once and closed: how a secret avoids the command line. env adds to the usual child environment."""
        try:
            self._proc = subprocess.Popen(command, cwd=cwd, stdout=subprocess.PIPE, stderr=subprocess.STDOUT,
                                          stdin=subprocess.DEVNULL if stdin is None else subprocess.PIPE,
                                          env={**child_env(), **(env or {})}, **spawn_flags())
            if stdin is not None:
                with self._proc.stdin as pipe:
                    pipe.write(stdin)
        except OSError as e:
            raise VortexError(f"Could not start the game: {e}") from e
        self.started = time.time()
        self._set_state("running")
        threading.Thread(target=self._read, name=f"game-out-{self.instance_id}", daemon=True).start()
        threading.Thread(target=self._pump, name=f"game-ui-{self.instance_id}", daemon=True).start()
        threading.Thread(target=self._wait, name=f"game-wait-{self.instance_id}", daemon=True).start()

    def _read(self) -> None:
        parser = LogParser()
        try:
            for raw in iter(self._proc.stdout.readline, b""):
                for line in parser.feed(raw.decode("utf-8", "replace")):
                    self._add(line)
        except (OSError, ValueError) as e:
            log.debug("Game output closed: %s", e)
        finally:
            self._reading.set()

    def _pump(self) -> None:
        while not self._reading.wait(FLUSH_EVERY):
            self._flush()
        self._flush()

    def _wait(self) -> None:
        code = self._proc.wait()
        self._reading.wait(2.0)  # children holding the pipe open must not hold up the exit state
        self.exit_code = code
        crashed = code != 0 and not self._stop_requested
        self.note(f"Game exited with code {code}", "ERROR" if crashed else "INFO")
        hint = self.exit_hint(code) if crashed else None
        if hint:
            self.note(hint, "ERROR")
        self._flush()
        try:
            self._on_exit(time.time() - self.started)
            if self.on_finish:
                self.on_finish(code, crashed, [e["text"] for e in self.lines()])
        except Exception:
            log.exception("Exit hooks failed")
        finally:
            self._set_state("crashed" if crashed else "stopped")

    def fail(self, message: str) -> None:
        """Preparation failed before a process existed."""
        self.note(message, "ERROR")
        self._set_state("crashed")

    def abort(self) -> None:
        self.note("Launch cancelled")
        self._set_state("stopped")

    def stop(self) -> None:
        proc = self._proc
        if proc is None or proc.poll() is not None:
            return
        self._stop_requested = True
        self.note("Stopping the game")
        threading.Thread(target=stop_tree, args=(proc, STOP_WAIT), name="game-kill", daemon=True).start()

    def wait_ended(self, timeout: float) -> bool:
        """True once the session has reached stopped or crashed (its exit hooks have run)."""
        return self._ended.wait(timeout)
