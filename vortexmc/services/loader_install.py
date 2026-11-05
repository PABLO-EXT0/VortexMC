"""Getting a loader's version profile: a JSON download (Fabric, Quilt) or the official installer (Forge, NeoForge)."""
from __future__ import annotations

import json
import logging
import os
import queue
import re
import shutil
import subprocess
import threading
import time
from pathlib import Path

from ..core.errors import FileSystemError, NetworkError, NotFoundError, VortexError
from ..core.fsutil import write_json
from ..core.proc import child_env, kill_tree
from ..core.tasks import Task
from . import loader_meta as meta_mod
from .downloader import Downloader, Item
from .gameproc import spawn_flags
from .net import fetch_bytes

log = logging.getLogger(__name__)

INSTALLER_TIMEOUT = 30 * 60
TAIL_LINES = 12
SHA1 = re.compile(r"\b[0-9a-f]{40}\b")


def fetch_profile(loader: str, mc: str, version: str) -> tuple[dict, bytes]:
    """The launcher profile Fabric or Quilt generates for this pair, and its raw bytes."""
    base = meta_mod.FABRIC_META if loader == "fabric" else meta_mod.QUILT_META
    name = meta_mod.LOADERS[loader]
    try:
        raw = fetch_bytes(f"{base}/versions/loader/{mc}/{version}/profile/json")
    except NetworkError as e:
        if "replied 4" in e.message:
            raise NotFoundError(f"{name} {version} is not available for Minecraft {mc}") from e
        raise
    try:
        data = json.loads(raw)
    except ValueError as e:
        raise NetworkError(f"{name} sent an invalid profile") from e
    check_profile(data, name)
    return data, raw


def check_profile(data: object, name: str) -> None:
    if not isinstance(data, dict) or not data.get("mainClass") or not isinstance(data.get("libraries"), list):
        raise VortexError(f"The {name} profile is damaged or unsupported")


def installer_url(loader: str, entry: dict) -> str:
    artifact, module = entry["artifact"], entry["module"]
    if loader == "forge":
        base = f"{meta_mod.FORGE_MAVEN}/net/minecraftforge/forge"
    else:
        base = f"{meta_mod.NEO_MAVEN}/net/neoforged/{module}"
    return f"{base}/{artifact}/{module}-{artifact}-installer.jar"


def installer_flag(entry: dict) -> str:
    # NeoForge's own installer takes the dashed form; the Forge-derived ones the camel-cased form.
    return "--install-client" if entry["module"] == "neoforge" else "--installClient"


def _hardlink_or_copy(src: Path, dest: Path) -> None:
    dest.parent.mkdir(parents=True, exist_ok=True)
    try:
        os.link(src, dest)
    except OSError:
        shutil.copyfile(src, dest)


def _sidecar_sha1(url: str, name: str) -> str:
    """The installer is a program we are about to run, so it never runs without its published checksum."""
    found = SHA1.search(fetch_bytes(url + ".sha1").decode("ascii", "ignore"))
    if not found:
        raise NetworkError(f"The {name} site published no valid checksum for its installer, so it was not run")
    return found.group(0)


def _run(cmd: list[str], cwd: Path, task: Task, span: tuple[float, float], name: str) -> None:
    try:
        proc = subprocess.Popen(cmd, cwd=cwd, stdin=subprocess.DEVNULL, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True,
                                encoding="utf-8", errors="replace", env=child_env(), **spawn_flags())
    except OSError as e:
        raise VortexError(f"Could not start Java for the {name} installer: {e}") from e
    lines: queue.Queue[str | None] = queue.Queue()

    def pump() -> None:
        for line in proc.stdout:  # type: ignore[union-attr]
            lines.put(line.rstrip())
        lines.put(None)
    threading.Thread(target=pump, daemon=True).start()
    tail: list[str] = []
    seen, deadline = 0, time.monotonic() + INSTALLER_TIMEOUT
    try:
        while True:
            task.check_cancelled()
            if time.monotonic() > deadline:
                raise VortexError(f"The {name} installer took too long and was stopped")
            try:
                line = lines.get(timeout=0.5)
            except queue.Empty:
                continue
            if line is None:
                break
            if line:
                seen += 1
                tail = [*tail, line][-TAIL_LINES:]
                task.update(span[0] + (span[1] - span[0]) * (1 - 0.97 ** seen), line[:90])
    except BaseException:
        kill_tree(proc)
        raise
    finally:
        proc.wait()
    if proc.returncode != 0:
        raise VortexError(f"The {name} installer failed (exit code {proc.returncode}): " + " | ".join(tail[-4:]),
                          details={"output": tail})


def copy_new(src: Path, dest: Path) -> None:
    """Merge a library tree into the shared one, replacing files whose size differs."""
    for root, _, files in os.walk(src):
        for f in files:
            s = Path(root) / f
            d = dest / s.relative_to(src)
            if d.is_file() and d.stat().st_size == s.stat().st_size:
                continue
            d.parent.mkdir(parents=True, exist_ok=True)
            shutil.copyfile(s, d)


def run_installer(loader: str, entry: dict, mc: str, *, work: Path, installers: Path, libraries: Path,
                  vanilla_json: Path, vanilla_jar: Path, java: str, dl: Downloader, task: Task,
                  span: tuple[float, float]) -> tuple[dict, bytes]:
    """Run the official installer headless in a scratch folder; keep its libraries and version JSON."""
    name = meta_mod.LOADERS[loader]
    lo, hi = span
    url = installer_url(loader, entry)
    jar = installers / url.rsplit("/", 1)[1]
    task.update(lo, f"Downloading the {name} installer")
    dl.run([Item(url, jar, None, _sidecar_sha1(url, name))], task, label=f"{name} installer", span=(lo, lo + (hi - lo) * 0.1))
    try:
        shutil.rmtree(work, ignore_errors=True)
        version_dir = work / "versions" / mc
        version_dir.mkdir(parents=True)
        shutil.copyfile(vanilla_json, version_dir / f"{mc}.json")
        _hardlink_or_copy(vanilla_jar, version_dir / f"{mc}.jar")
        write_json(work / "launcher_profiles.json", {"profiles": {}, "version": 3})
    except OSError as e:
        raise FileSystemError(f"Could not prepare the installer folder: {e}") from e
    try:
        _run([java, "-jar", str(jar), installer_flag(entry), str(work)], work, task,
             (lo + (hi - lo) * 0.1, hi - (hi - lo) * 0.05), name)
        found = [d for d in sorted((work / "versions").iterdir()) if d.name != mc and (d / f"{d.name}.json").is_file()]
        if len(found) != 1:
            raise VortexError(f"The {name} installer finished but did not create a version profile")
        raw = (found[0] / f"{found[0].name}.json").read_bytes()
        try:
            profile = json.loads(raw)
        except ValueError as e:
            raise VortexError(f"The {name} installer wrote a damaged profile") from e
        check_profile(profile, name)
        task.update(hi - (hi - lo) * 0.05, "Saving libraries")
        try:
            copy_new(work / "libraries", libraries)
        except OSError as e:
            raise FileSystemError(f"Could not save the {name} libraries: {e}") from e
        return profile, raw
    finally:
        shutil.rmtree(work, ignore_errors=True)
        jar.unlink(missing_ok=True)
