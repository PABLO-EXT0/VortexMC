"""Horizon runtime: signed builds, resources prepared from the player's Minecraft, launch plans.

Follows Horizon's Launch API (docs/api/launch.md, launch-guide.md), `experimental` upstream, so each
build is asked what it takes and only listed options are passed. Upstream asks launchers to fetch
Mojang's files for Horizon only for a signed-in owner: without one, the files must already be in the
player's own Minecraft install. `Accounts.owner_session` turns on the download path (M4).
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
from dataclasses import dataclass
from pathlib import Path
from typing import Callable

from ..core.errors import FileSystemError, ValidationError, VortexError
from ..core.fsutil import read_json, write_json
from ..core.paths import Paths
from ..core.tasks import Task
from .accounts import Accounts
from .downloader import Downloader, Item
from .gameproc import spawn_flags
from .horizon_prepare import default_minecraft_dirs, has_version, run_preparer
from .horizon_release import RELEASE_URL, Release, asset_name, read_release
from .java import JavaManager, host_arch, safe_extract
from .mojang import Mojang
from .net import fetch_bytes, fetch_json

log = logging.getLogger(__name__)

EXE = ".exe" if sys.platform == "win32" else ""
API_LINE = "0.1."
BUILD_ID = re.compile(r"^[A-Za-z0-9._-]{1,64}$")
BUILD_FILE = "vortexmc-build.json"
RESOURCES_MARK = "horizon-resources.json"
PROGRAMS = ("horizon-client", "horizon-prepare", "horizon-server", "horizon-ctl")
CLIENT_NEEDS = ("--resources", "--game-dir", "--home")
PREPARE_NEEDS = ("--prepare", "--server-jar", "--output", "--complete", "--progress", "--java-home", "--check")
CHECK_TIMEOUT = 60


class HorizonSetup(VortexError):
    """Something the player has to do on the Horizon page before this works."""
    code = "horizon_setup"


@dataclass
class HorizonPlan:
    command: list[str]
    cwd: Path
    stdin: bytes | None
    build: dict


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
    def __init__(self, paths: Paths, downloader: Downloader, mojang: Mojang, java: JavaManager, accounts: Accounts,
                 *, release_url: str = RELEASE_URL, asset: str | None = None,
                 minecraft_dirs: Callable[[], list[Path]] = default_minecraft_dirs):
        self.root = paths.root / "horizon"
        self.tmp = paths.tmp_dir
        self.dl, self.mojang, self.java, self.accounts = downloader, mojang, java, accounts
        self.release_url, self.minecraft_dirs = release_url, minecraft_dirs
        self.asset = asset if asset is not None else asset_name()
        self._busy = threading.Lock()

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
                                 stdin=subprocess.DEVNULL, timeout=CHECK_TIMEOUT, **spawn_flags())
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

    def install(self, task: Task) -> dict:
        if not self._busy.acquire(blocking=False):
            raise ValidationError("Horizon is already installing or preparing")
        try:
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
        finally:
            self._busy.release()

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

    # --- the player's files ---
    def find_minecraft(self, version: str) -> Path | None:
        saved = (read_json(self.root / "state.json") or {}).get("minecraft_dir")
        options = [Path(saved)] if saved else []
        return next((d for d in [*options, *self.minecraft_dirs()] if has_version(d, version)), None)

    def _remember_files(self, version: str, minecraft_dir: str, server_jar: str) -> Path | None:
        found = None
        if minecraft_dir:
            found = Path(minecraft_dir).expanduser()
            if not has_version(found, version):
                raise ValidationError(f"No Minecraft {version} in {found}. Play {version} once in the official "
                                      "launcher, or pick the folder that holds its versions folder.")
            write_json(self.root / "state.json", {"minecraft_dir": str(found)})
        if server_jar:
            source = Path(server_jar).expanduser()
            if not source.is_file():
                raise ValidationError(f"There is no file at {source}")
            target = self.server_jar(version)
            target.parent.mkdir(parents=True, exist_ok=True)
            try:
                shutil.copyfile(source, target.with_suffix(".tmp"))
                os.replace(target.with_suffix(".tmp"), target)
            except OSError as e:
                raise VortexError(f"Could not copy the server jar: {e}") from e
        return found or self.find_minecraft(version)

    def _owner_files(self, version: str, task: Task) -> list[str]:
        """Downloaded through the normal pipeline, only ever for a signed-in owner."""
        task.update(0.0, f"Downloading Minecraft {version}")
        meta = self.mojang.meta(version)
        self.mojang.install(meta, self.root / "owner-game", task)
        spec = (meta.get("downloads") or {}).get("server")
        if not isinstance(spec, dict) or not spec.get("url"):
            raise VortexError(f"Minecraft {version} lists no server jar")
        self.dl.run([Item(spec["url"], self.server_jar(version), size=spec.get("size"), sha1=spec.get("sha1"))],
                    task, label="Server jar", span=(0.8, 0.9))
        return ["--version-json", str(self.mojang.version_dir(version) / f"{version}.json"),
                "--client-jar", str(self.mojang.client_jar(version)),
                "--libraries-dir", str(self.mojang.libraries_dir), "--assets-dir", str(self.mojang.assets_dir)]

    def prepare(self, task: Task, build_id: str = "", minecraft_dir: str = "", server_jar: str = "") -> dict:
        if not self._busy.acquire(blocking=False):
            raise ValidationError("Horizon is already installing or preparing")
        try:
            build = self.build(build_id)
            version, reply = build["minecraft"], build["prepare"]
            game = self._remember_files(version, minecraft_dir, server_jar)
            if self.accounts.owner_session():
                source = self._owner_files(version, task)
            elif game is None:
                raise HorizonSetup(f"Horizon needs your own Minecraft {version}. Play {version} once in the official "
                                   "launcher, or pick the folder of a launcher that has it.")
            else:
                source = ["--minecraft-dir", str(game)]
            jar = self.server_jar(version)
            if not jar.is_file():
                raise HorizonSetup(f"Horizon needs the Minecraft {version} server jar once. Pick it on the Horizon page.")
            task.check_cancelled()
            java = self.java.find(build["java_major"], host_arch()) or self.java.install(
                build["java_major"], task, arch=host_arch(), span=(0.9, 0.95))
            output = self.prepared_dir(build["id"])
            output.mkdir(parents=True, exist_ok=True)
            task.update(0.1 if not self.accounts.owner_session() else 0.95, "Preparing resources")
            run_preparer([str(self.program(build["id"], "horizon-prepare")), "--prepare", "--server-jar", str(jar),
                          *source, "--output", str(output), "--complete", "--progress", "json",
                          "--java-home", str(Path(java["path"]).parent.parent)],
                         self.build_dir(build["id"]), task, (0.1, 1.0))
            return self.build(build["id"])
        finally:
            self._busy.release()

    def check(self, build: dict) -> str | None:
        """None when ready, else what is missing."""
        try:
            res = subprocess.run(
                [str(self.program(build["id"], "horizon-prepare")), "--check", "--output", str(self.prepared_dir(build["id"]))],
                cwd=self.build_dir(build["id"]), capture_output=True, stdin=subprocess.DEVNULL,
                timeout=CHECK_TIMEOUT, **spawn_flags())
        except (OSError, subprocess.TimeoutExpired) as e:
            raise VortexError(f"Could not check Horizon's resources: {e}") from e
        if res.returncode == 0:
            return None
        text = (res.stdout or res.stderr).decode("utf-8", "replace").strip()
        return text.splitlines()[0] if text else f"code {res.returncode}"

    # --- launching ---
    def plan(self, instance: dict, account: dict, game_dir: Path) -> HorizonPlan:
        build = self.build(str(instance.get("horizon_build") or ""))
        gap = self.check(build)
        if gap:
            raise HorizonSetup(f"Horizon's resources need preparing ({gap}). Open the Horizon page.")
        reply = build["client"]
        command = [str(self.program(build["id"], "horizon-client")), "--resources", str(self.prepared_dir(build["id"])),
                   "--game-dir", str(game_dir), "--home", str(game_dir)]
        width, height = instance.get("width"), instance.get("height")
        if width and height and lists(reply, "--width") and lists(reply, "--height"):
            command += ["--width", str(width), "--height", str(height)]
        session = self.accounts.owner_session()
        stdin = None
        if session and lists(reply, "--session-stdin"):
            command.append("--session-stdin")
            stdin = json.dumps(session).encode("utf-8")  # never on the command line
        else:
            # An offline name has no Launch API option; this is the file the game keeps it in.
            (game_dir / "horizon-player.txt").write_text(f"name:{account['name']}\n", encoding="utf-8")
        return HorizonPlan(command, game_dir, stdin, build)

    def mods(self, game_dir: Path) -> list[str]:
        folder = game_dir / "horizon-mods"
        if not folder.is_dir():
            return []
        return sorted(p.name for p in folder.iterdir() if p.suffix == ".hmod" or (p / "horizon-mod.toml").is_file())

    def status(self) -> dict:
        builds = self.builds()
        newest = builds[0] if builds else None
        version = newest["minecraft"] if newest else None
        game = self.find_minecraft(version) if version else None
        owner = self.accounts.owner_session() is not None
        jar = bool(version and self.server_jar(version).is_file())
        if newest is None:
            step = "install"
        elif newest["prepared"]:
            step = "ready"
        else:
            step = "prepare" if owner or (game and jar) else "files"
        return {"supported": self.asset is not None, "step": step, "owner": owner, "minecraft": version,
                "java_major": newest["java_major"] if newest else None,
                "minecraft_dir": str(game) if game else "", "server_jar": jar,
                "builds": [{k: b.get(k) for k in ("id", "title", "horizon", "minecraft", "launch_api", "prepared")}
                           for b in builds]}
