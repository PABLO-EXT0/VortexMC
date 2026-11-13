"""Horizon runtime: signed builds, resources prepared from the player's Minecraft, launch plans.

Follows Horizon's Launch API (docs/api/launch.md, launch-guide.md), `experimental` upstream, so each
build is asked what it takes and only listed options are passed. Game files go through the normal
Mojang pipeline into the shared cache, so an existing vanilla instance of that version saves the
download. The version JSON is the exact one the build pins, not Mojang's newest: Mojang republishes
it, and a build refuses any it does not know.
"""
from __future__ import annotations

import json
import logging
import os
import re
import shutil
import stat
import subprocess
import sys
import threading
import time
from contextlib import contextmanager
from dataclasses import dataclass
from pathlib import Path

from ..core.errors import FileSystemError, ValidationError, VortexError
from ..core.fsutil import read_json, write_bytes, write_json
from ..core.paths import Paths
from ..core.proc import child_env
from ..core.security import safe_extract
from ..core.tasks import SubTask, Task
from .downloader import Downloader, Item, is_valid
from .gameproc import spawn_flags
from .horizon_prepare import run_preparer
from .horizon_release import RELEASE_URL, Release, asset_name, read_release
from .java import JavaManager, host_arch
from .mojang import Mojang
from .net import fetch_bytes, fetch_json

log = logging.getLogger(__name__)

EXE = ".exe" if sys.platform == "win32" else ""
API_LINE = "0.1."
BUILD_ID = re.compile(r"^[A-Za-z0-9._-]{1,64}\Z")
BUILD_FILE = "vortexmc-build.json"
RESOURCES_MARK = "horizon-resources.json"
PROGRAMS = ("horizon-client", "horizon-prepare", "horizon-server", "horizon-ctl")
CLIENT_NEEDS = ("--resources", "--game-dir", "--home")
PREPARE_NEEDS = ("--prepare", "--server-jar", "--output", "--complete", "--progress", "--java-home", "--check")
CHECK_TIMEOUT = 60
PINNED_JSON = "https://piston-meta.mojang.com/v1/packages/{sha1}/{version}.json"


class HorizonSetup(VortexError):
    """Something the player has to do on the Horizon page before this works."""
    code = "horizon_setup"


@dataclass
class HorizonPlan:
    command: list[str]
    cwd: Path
    stdin: bytes | None
    build: dict
    env: dict[str, str] | None = None   # added to the game's environment: an offline skin for the player's name


def offline_skin_env(look: dict | None) -> dict[str, str]:
    """Horizon draws an offline player's skin and cape from these (docs: its launcher's skins.rs). A build that predates them ignores them."""
    env = {}
    if look and look.get("skin"):
        env = {"HORIZON_OFFLINE_SKIN": look["skin"], "HORIZON_OFFLINE_SKIN_MODEL": "slim" if look.get("model") == "slim" else "classic"}
    if look and look.get("cape"):
        env["HORIZON_OFFLINE_CAPE"] = look["cape"]
    return env


def exit_hint(code: int) -> str | None:
    """What each Launch API exit code asks a launcher to show."""
    if code == 2:
        return "Horizon refused the launch options. This is a VortexMC bug, please report it."
    if code in (1, 101):
        return "Horizon stopped on an error. The crash report's path is on the last line above."
    return None


def lists(reply: dict, option: str) -> bool:
    return any(isinstance(o, dict) and o.get("name") == option for o in reply.get("options") or [])


def missing(reply: dict, options: tuple[str, ...]) -> list[str]:
    return [o for o in options if not lists(reply, o)]


class Horizon:
    def __init__(self, paths: Paths, downloader: Downloader, mojang: Mojang, java: JavaManager,
                 *, release_url: str = RELEASE_URL, asset: str | None = None, pinned_json: str = PINNED_JSON):
        self.root = paths.root / "horizon"
        self.tmp = paths.tmp_dir
        self.dl, self.mojang, self.java = downloader, mojang, java
        self.release_url, self.pinned_json = release_url, pinned_json
        self.asset = asset if asset is not None else asset_name()
        self._busy = threading.Lock()
        self.native = None    # horizon_native.HorizonNative: which program an instance with native mods plays
        self.channels = None  # horizon_channels.HorizonChannels: whether this instance may play this build at all

    # --- layout ---
    def build_dir(self, build_id: str) -> Path:
        if not BUILD_ID.match(build_id):
            raise ValidationError("Bad Horizon build id")
        return self.root / "builds" / build_id

    def prepared_dir(self, build_id: str) -> Path:
        self.build_dir(build_id)
        return self.root / "prepared" / build_id

    def server_jar(self, version: str) -> Path:
        return self.root / "server-jars" / f"{self.mojang.version_dir(version).name}.jar"

    # --- builds ---
    def builds(self) -> list[dict]:
        """Installed builds, newest first."""
        folder = self.root / "builds"
        found = []
        if folder.is_dir():
            for d in folder.iterdir():
                data = read_json(d / BUILD_FILE)
                if isinstance(data, dict) and data.get("id") == d.name:
                    found.append({**data, "prepared": (self.prepared_dir(d.name) / RESOURCES_MARK).is_file()})
        return sorted(found, key=lambda b: -float(b.get("installed") or 0))

    def build(self, build_id: str = "") -> dict:
        builds = self.builds()
        if not builds:
            raise HorizonSetup("Install Horizon on the Horizon page first")
        if not build_id:
            return builds[0]
        for b in builds:
            if b["id"] == build_id:
                return b
        raise HorizonSetup(f"Horizon build {build_id} is not installed. Pick another in the instance settings.")

    def program(self, build_id: str, name: str) -> Path:
        return self.build_dir(build_id) / f"{name}{EXE}"

    def latest(self) -> Release:
        if self.asset is None:
            raise VortexError("Horizon publishes no build for this computer")
        data, _ = fetch_json(self.release_url)
        return read_release(data, self.asset, fetch_bytes)

    def _ask(self, program: Path) -> dict:
        """The Launch API handshake. Runs nothing else, so it is safe on a fresh build."""
        try:
            res = subprocess.run([str(program), "--launch-api"], cwd=program.parent, capture_output=True,
                                 stdin=subprocess.DEVNULL, timeout=CHECK_TIMEOUT, env=child_env(), **spawn_flags())
            reply = json.loads(res.stdout)
        except (OSError, subprocess.TimeoutExpired, ValueError) as e:
            raise VortexError(f"{program.name} does not run on this computer: {e}") from e
        if res.returncode != 0 or not isinstance(reply, dict):
            text = res.stderr.decode("utf-8", "replace").strip()
            raise VortexError(f"{program.name} does not run on this computer: {text or res.returncode}")
        if not str(reply.get("launch_api", "")).startswith(API_LINE):
            raise VortexError(f"This Horizon build speaks Launch API {reply.get('launch_api')}; "
                              f"VortexMC supports {API_LINE}x. Update VortexMC.")
        return reply

    def setup(self, task: Task) -> dict:
        """The one-button path: the current build, its Minecraft and Java, and its resources."""
        with self._exclusive():
            build = self._install(SubTask(task, 0.0, 0.2))
            if build["prepared"] and self.check(build) is None:
                return build
            return self._prepare(build, SubTask(task, 0.2, 1.0))

    def prepare(self, task: Task, build_id: str = "") -> dict:
        with self._exclusive():
            return self._prepare(self.build(build_id), task)

    @contextmanager
    def _exclusive(self):
        if not self._busy.acquire(blocking=False):
            raise ValidationError("Horizon is already installing or preparing")
        try:
            yield
        finally:
            self._busy.release()

    def _install(self, task: Task | SubTask) -> dict:
        task.update(0.0, "Reading the current build")
        release = self.latest()
        task.check_cancelled()
        dest = self.build_dir(release.id)
        if (dest / BUILD_FILE).is_file():
            return self.build(release.id)
        work = self.tmp / f"horizon-{release.id}"
        shutil.rmtree(work, ignore_errors=True)
        try:
            archive = work / release.asset
            self.dl.run([Item(release.url, archive, size=release.size, sha256=release.sha256)], task,
                        label="Horizon", span=(0.0, 0.9), thorough=True)
            task.check_cancelled()
            task.update(0.9, "Unpacking")
            self._unpack(archive, work / "unpacked", dest, release)
        finally:
            shutil.rmtree(work, ignore_errors=True)
        return self.build(release.id)

    def _unpack(self, archive: Path, unpacked: Path, dest: Path, release: Release) -> None:
        unpacked.mkdir(parents=True)
        safe_extract(archive, unpacked)
        entries = list(unpacked.iterdir())
        top = entries[0] if len(entries) == 1 and entries[0].is_dir() else unpacked
        if not (top / f"horizon-client{EXE}").is_file() or not (top / f"horizon-prepare{EXE}").is_file():
            raise VortexError("The Horizon download is missing its programs")
        for name in PROGRAMS:  # zip archives lose the executable bit
            path = top / f"{name}{EXE}"
            if path.is_file() and os.name == "posix":
                path.chmod(path.stat().st_mode | stat.S_IXUSR | stat.S_IXGRP | stat.S_IXOTH)
        client = self._ask(top / f"horizon-client{EXE}")
        prep = self._ask(top / f"horizon-prepare{EXE}")
        for reply, needed in ((client, CLIENT_NEEDS), (prep, PREPARE_NEEDS)):
            if gaps := missing(reply, needed):
                raise VortexError(f"This Horizon build lacks options VortexMC needs: {', '.join(gaps)}")
        if not isinstance(prep.get("minecraft"), str) or not isinstance(prep.get("java_major"), int):
            raise VortexError("This Horizon build does not say which Minecraft it needs")
        write_json(top / BUILD_FILE, {
            "id": release.id, "title": release.title, "installed": time.time(), "sha256": release.sha256,
            "horizon": str(client.get("horizon", "")), "launch_api": str(client.get("launch_api")),
            "minecraft": prep["minecraft"], "java_major": prep["java_major"],
            "client": client, "prepare": prep})
        dest.parent.mkdir(parents=True, exist_ok=True)
        shutil.rmtree(dest, ignore_errors=True)
        shutil.move(str(top), dest)

    def remove(self, build_id: str) -> None:
        try:  # the build last: a failure leaves it listed, so it can be removed again
            for path in (self.prepared_dir(build_id), self.build_dir(build_id)):
                if path.exists():
                    shutil.rmtree(path)
        except OSError as e:
            raise FileSystemError(f"Could not remove the build. Is it running? ({e})") from e

    # --- game files and resources ---
    def _pinned_meta(self, build: dict) -> tuple[dict, Path]:
        """The version JSON this build pins, and where it is saved."""
        version = build["minecraft"]
        lock = read_json(self.build_dir(build["id"]) / "research-lock.json")
        pin = (lock.get("minecraft") or {}).get("manifest_sha1") if isinstance(lock, dict) else None
        if not isinstance(pin, str) or not re.fullmatch(r"[0-9a-f]{40}", pin):
            raise VortexError("This Horizon build does not say which Minecraft files it needs")
        path = self.root / "minecraft" / f"{self.mojang.version_dir(version).name}-{pin}.json"
        if not is_valid(Item("", path, sha1=pin), True):
            _, raw = fetch_json(self.pinned_json.format(sha1=pin, version=version), sha1=pin)
            write_bytes(path, raw)
        meta = read_json(path)
        if not isinstance(meta, dict):
            raise VortexError(f"Could not read the Minecraft {version} version file")
        return meta, path

    def _game_files(self, build: dict, task: SubTask) -> list[str]:
        """Client, libraries, assets and server jar; what the shared cache already holds is not fetched."""
        version = build["minecraft"]
        task.update(0.0, f"Getting Minecraft {version}")
        meta, path = self._pinned_meta(build)
        self.mojang.install(meta, self.root / "minecraft", SubTask(task, 0.0, 0.9))
        spec = (meta.get("downloads") or {}).get("server")
        if not isinstance(spec, dict) or not spec.get("url"):
            raise VortexError(f"Minecraft {version} lists no server jar")
        jar = self.server_jar(version)
        self.dl.run([Item(spec["url"], jar, size=spec.get("size"), sha1=spec.get("sha1"))], task,
                    label="Server jar", span=(0.9, 1.0))
        return ["--version-json", str(path), "--client-jar", str(self.mojang.client_jar(version)),
                "--libraries-dir", str(self.mojang.libraries_dir), "--assets-dir", str(self.mojang.assets_dir),
                "--server-jar", str(jar)]

    def _prepare(self, build: dict, task: Task | SubTask) -> dict:
        files = self._game_files(build, SubTask(task, 0.0, 0.5))
        task.check_cancelled()
        java = self.java.find(build["java_major"], host_arch()) or self.java.install(
            build["java_major"], SubTask(task, 0.5, 0.6), arch=host_arch())
        output = self.prepared_dir(build["id"])
        output.mkdir(parents=True, exist_ok=True)
        task.update(0.6, "Preparing resources")
        run_preparer([str(self.program(build["id"], "horizon-prepare")), "--prepare", *files, "--output", str(output),
                      "--complete", "--progress", "json", "--java-home", str(Path(java["path"]).parent.parent)],
                     self.build_dir(build["id"]), task, (0.6, 1.0))
        return self.build(build["id"])

    def check(self, build: dict) -> str | None:
        """None when ready, else what is missing."""
        try:
            res = subprocess.run(
                [str(self.program(build["id"], "horizon-prepare")), "--check", "--output", str(self.prepared_dir(build["id"]))],
                cwd=self.build_dir(build["id"]), capture_output=True, stdin=subprocess.DEVNULL,
                timeout=CHECK_TIMEOUT, env=child_env(), **spawn_flags())
        except (OSError, subprocess.TimeoutExpired) as e:
            raise VortexError(f"Could not check Horizon's resources: {e}") from e
        if res.returncode == 0:
            return None
        text = (res.stdout or res.stderr).decode("utf-8", "replace").strip()
        return text.splitlines()[0] if text else f"code {res.returncode}"

    # --- launching ---
    def require_prepared(self, instance: dict, plain: bool = False) -> None:
        """Quick and before a game session exists, so an unfinished setup is not reported as a crash."""
        if self.channels:
            self.channels.check(instance)
        base = self._pinned(instance) if plain else self._modded(instance)[1]    # Safe mode plays the base: a stale mod build is no obstacle
        build = self.build(base or self._chosen(instance))
        if not build["prepared"]:
            raise HorizonSetup("Horizon is not ready yet. Finish setting it up on the Horizon page.")

    @staticmethod
    def _chosen(instance: dict) -> str:
        """The official build of an instance: a Native instance's own build name is not one."""
        chosen = str(instance.get("horizon_build") or "")
        return "" if chosen.startswith("native-") else chosen

    def _modded(self, instance: dict) -> tuple[Path | None, str]:
        """The modded program and the base it was built from: a build keeps reading its own base's resources."""
        found = self.native.client_for(instance) if self.native else None
        return found if found else (None, self._pinned(instance))

    def _pinned(self, instance: dict) -> str:
        """The official build under a Native instance. It plays this with its mods off, so its worlds never jump ahead."""
        return self.native.base_of(instance["id"])["id"] if self.native and instance.get("horizon_channel") == "native" else ""

    def plan(self, instance: dict, account: dict, game_dir: Path, session: dict | None = None, look: dict | None = None) -> HorizonPlan:
        if self.channels:
            self.channels.check(instance)
        modded, base = self._modded(instance)
        build = self.build(base or self._chosen(instance))
        gap = self.check(build)
        if gap:
            raise HorizonSetup(f"Horizon's resources need preparing ({gap}). Open the Horizon page.")
        reply = build["client"]
        command = [str(modded or self.program(build["id"], "horizon-client")), "--resources", str(self.prepared_dir(build["id"])),
                   "--game-dir", str(game_dir), "--home", str(game_dir)]
        width, height = instance.get("width"), instance.get("height")
        if width and height and lists(reply, "--width") and lists(reply, "--height"):
            command += ["--width", str(width), "--height", str(height)]
        stdin = None
        if session and lists(reply, "--session-stdin"):
            command.append("--session-stdin")
            stdin = json.dumps(session).encode("utf-8")  # never on the command line
        else:
            # An offline name has no Launch API option; this is the file the game keeps it in.
            (game_dir / "horizon-player.txt").write_text(f"name:{account['name']}\n", encoding="utf-8")
        return HorizonPlan(command, game_dir, stdin, build, offline_skin_env(look) if stdin is None else None)

    def mods(self, game_dir: Path) -> list[str]:
        folder = game_dir / "horizon-mods"
        if not folder.is_dir():
            return []
        return sorted(p.name for p in folder.iterdir() if p.suffix == ".hmod" or (p / "horizon-mod.toml").is_file())

    def status(self) -> dict:
        builds = self.builds()
        newest = builds[0] if builds else None
        step = "install" if newest is None else "ready" if newest["prepared"] else "prepare"
        return {"supported": self.asset is not None, "step": step, "minecraft": newest["minecraft"] if newest else None,
                "builds": [{k: b.get(k) for k in ("id", "title", "horizon", "minecraft", "launch_api", "prepared")}
                           for b in builds]}
