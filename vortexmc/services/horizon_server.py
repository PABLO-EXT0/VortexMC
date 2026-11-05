"""A Horizon dedicated server, driven through `horizon-server` (a stable upstream API, docs/api/server.md).

Its supervisor keeps the server up on its own, so it outlives the launcher.
"""
from __future__ import annotations

import json
import re
import subprocess
from pathlib import Path

from ..core.proc import child_env
from ..core.errors import ValidationError, VortexError
from .gameproc import spawn_flags
from .horizon import Horizon, HorizonSetup

WORLD = re.compile(r"^[A-Za-z0-9 _-]{1,48}\Z")
QUICK = 30
START = 330  # `start` waits for the game; upstream's own update timeout is 300 s


class HorizonServer:
    def __init__(self, folder: Path, horizon: Horizon):
        self.folder, self.horizon = folder, horizon

    def _program(self) -> tuple[Path, dict]:
        build = self.horizon.build()
        program = self.horizon.program(build["id"], "horizon-server")
        if not program.is_file():
            raise HorizonSetup("This Horizon build has no dedicated server")
        return program, build

    def _run(self, *args: str, timeout: float = QUICK) -> subprocess.CompletedProcess:
        program, _ = self._program()
        self.folder.mkdir(parents=True, exist_ok=True)
        try:
            return subprocess.run([str(program), "--dir", str(self.folder), *args], capture_output=True,
                                  encoding="utf-8", errors="replace", stdin=subprocess.DEVNULL,
                                  timeout=timeout, env=child_env(), **spawn_flags())
        except subprocess.TimeoutExpired as e:
            raise VortexError(f"horizon-server {args[0]} did not finish in time") from e
        except OSError as e:
            raise VortexError(f"Could not run horizon-server: {e}") from e

    def _must(self, *args: str, timeout: float = QUICK) -> str:
        res = self._run(*args, timeout=timeout)
        if res.returncode != 0:
            lines = (res.stderr or res.stdout).strip().splitlines()
            raise VortexError(lines[-1] if lines else f"horizon-server {args[0]} failed")
        return res.stdout

    @property
    def configured(self) -> bool:
        return (self.folder / "server.toml").is_file()

    def status(self) -> dict:
        out = {"available": False, "configured": self.configured, "phase": "stopped", "tps": None}
        try:
            self._program()
        except HorizonSetup:
            return out
        out["available"] = True
        if not out["configured"]:
            return out
        res = self._run("status", "--json")
        try:
            data = json.loads(res.stdout) if res.returncode == 0 else {}
        except ValueError:
            data = {}
        if isinstance(data, dict):
            out["phase"] = str(data.get("phase") or "stopped")
            game = data.get("game")
            out["tps"] = game.get("tps") if isinstance(game, dict) else None
        return out

    def setup(self, *, eula: bool, world: str, port: int, offline: bool) -> dict:
        if eula is not True:
            raise ValidationError("Agree to the Minecraft EULA first")
        if not WORLD.match(world):
            raise ValidationError("World names are letters, digits, spaces, _ or -")
        _, build = self._program()
        if not build["prepared"]:
            raise HorizonSetup("Prepare Horizon's resources first")
        args = ["init", "--eula", "--yes", "--world", world, "--port", str(port)]
        self._must(*args, *(["--offline"] if offline else []))
        self._must("config", "set", f"engine.resources={self.horizon.prepared_dir(build['id'])}")
        return self.status()

    def start(self) -> None:
        self._must("start", timeout=START)

    def stop(self) -> None:
        self._must("stop", timeout=START)

    def logs(self) -> list[str]:
        return self._run("logs", "-n", "200").stdout.splitlines()

    def command(self, text: str) -> str:
        words = text.strip().lstrip("/").split()
        if not words:
            raise ValidationError("Type a command")
        return self._must("cmd", *words)
