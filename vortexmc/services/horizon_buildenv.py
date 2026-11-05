"""How build tools run: scrubbed environment, no admin, caps on time and disk, and the whole tree stopped on cancel.

This limits accidents and casual theft. It is not a sandbox: build scripts and the compiled game are code that runs as
the player (docs/SECURITY.md says so plainly).
"""
from __future__ import annotations

import ctypes
import logging
import os
import re
import shutil
import subprocess
import sys
import threading
import time
from collections import deque
from pathlib import Path
from typing import Callable
from urllib.parse import urlsplit

from ..core.errors import FileSystemError, TaskCancelled, VortexError
from ..core.proc import stop_tree
from ..core.security import redact_text
from ..core.tasks import SubTask, Task
from .gameproc import spawn_flags
from .horizon_toolchain import Toolchain

log = logging.getLogger(__name__)

MAX_STEP_SECONDS = 2 * 60 * 60
MAX_BUILD_BYTES = 40 * 1024 ** 3
DISK_CHECK_SECONDS = 15.0
STOP_WAIT = 5.0
READ_CHUNK = 4096
TAIL_LINES = 12
BELOW_NORMAL = 0x00004000
SYSTEM_PATH = {"win32": ("{root}\\System32", "{root}", "{root}\\System32\\Wbem"),
               "darwin": ("/usr/bin", "/bin", "/usr/sbin", "/sbin", "/opt/homebrew/bin", "/usr/local/bin"),
               "linux": ("/usr/local/bin", "/usr/bin", "/bin", "/run/current-system/sw/bin")}
KEEP_ALWAYS = ("SYSTEMROOT", "WINDIR", "PROCESSOR_ARCHITECTURE", "NUMBER_OF_PROCESSORS", "PKG_CONFIG_PATH", "CARGO_BUILD_JOBS")
KEEP_FOR_NETWORK = ("HTTPS_PROXY", "https_proxy", "HTTP_PROXY", "http_proxy", "NO_PROXY", "no_proxy", "SSL_CERT_FILE", "SSL_CERT_DIR", "CARGO_HTTP_CAINFO")
LINE_END = re.compile(r"[\r\n]+")
ANSI = re.compile(r"\x1b\[[0-9;?]*[A-Za-z]")
ERROR_LINE = re.compile(r"^(error(\[E\d+\])?:|\s*--> )")
COMPILING = re.compile(r"^\s*Compiling (\S+) v?(\S+)")
BUILDING = re.compile(r"Building \[[^\]]*\]\s*(\d+)/(\d+)")


class BuildRefused(VortexError):
    code = "build_refused"


def is_admin() -> bool:
    try:
        if sys.platform == "win32":
            return bool(ctypes.windll.shell32.IsUserAnAdmin())   # type: ignore[attr-defined]
        return os.geteuid() == 0
    except (AttributeError, OSError):
        return False


def _has_credentials(url: str) -> bool:
    try:
        parts = urlsplit(url)
    except ValueError:
        return True
    return bool(parts.username or parts.password)


def scrubbed_env(*, home: Path, tmp: Path, cargo_home: Path, chain: Toolchain, network: bool, environ: dict | None = None,
                 extra: dict | None = None) -> dict[str, str]:
    """An allow list, built from nothing. Tokens, keyring and session sockets, SSH agents, display and D-Bus addresses, and
    every Rust or compiler setting of the player's stay out, because nothing not named here gets in."""
    source = os.environ if environ is None else environ
    platform_key = "win32" if sys.platform == "win32" else "darwin" if sys.platform == "darwin" else "linux"
    root = source.get("SYSTEMROOT", "C:\\Windows")
    system = [p.format(root=root) for p in SYSTEM_PATH[platform_key]]
    tools = [str(chain.bin), *([str(chain.mingw_bin)] if chain.mingw_bin.is_dir() else [])]
    env = {"PATH": os.pathsep.join([*tools, *system]), "HOME": str(home), "USERPROFILE": str(home), "CARGO_HOME": str(cargo_home),
           "RUSTC": str(chain.rustc), "TMPDIR": str(tmp), "TMP": str(tmp), "TEMP": str(tmp), "LANG": "C.UTF-8", "LC_ALL": "C.UTF-8",
           "CARGO_TERM_COLOR": "never", "CARGO_TERM_PROGRESS_WHEN": "always", "CARGO_TERM_PROGRESS_WIDTH": "100",
           "CARGO_NET_OFFLINE": "false" if network else "true", "NO_COLOR": "1"}
    for name in KEEP_ALWAYS:
        if source.get(name):
            env[name] = source[name]
    if network:
        for name in KEEP_FOR_NETWORK:
            value = source.get(name)
            if value and not _has_credentials(value):
                env[name] = value
    env.update(extra or {})
    return env


def tree_bytes(path: Path) -> int:
    total = 0
    for folder, _, files in os.walk(path):
        for name in files:
            try:
                total += os.lstat(os.path.join(folder, name)).st_size
            except OSError:
                pass
    return total


def free_bytes(path: Path) -> int:
    probe = path
    while not probe.exists() and probe != probe.parent:
        probe = probe.parent
    return shutil.disk_usage(probe).free


def low_priority(command: list[str]) -> tuple[list[str], dict]:
    """Below the player's own programs, so a game in play stays smooth."""
    if sys.platform == "win32":
        flags = spawn_flags()
        return command, {**flags, "creationflags": flags["creationflags"] | BELOW_NORMAL}
    nice = shutil.which("nice")
    return ([nice, "-n", "19", *command] if nice else command), spawn_flags()


def clean_line(text: str) -> str:
    return ANSI.sub("", text).rstrip()


def parse_progress(line: str) -> dict | None:
    """Cargo's own output: which crate, and how many of how many."""
    if found := BUILDING.search(line):
        return {"done": int(found[1]), "total": int(found[2])}
    if found := COMPILING.match(line):
        return {"crate": found[1]}
    return None


class LogSink:
    """The build log: redacted, one file per attempt, and a tail the UI can poll."""

    def __init__(self, path: Path, keep: int = 400):
        path.parent.mkdir(parents=True, exist_ok=True)
        self.path = path
        self._file = path.open("w", encoding="utf-8", errors="replace")
        self.tail: deque[str] = deque(maxlen=keep)
        self._lock = threading.Lock()

    def write(self, line: str) -> None:
        clean = redact_text(clean_line(line))
        with self._lock:
            self.tail.append(clean)
            try:
                self._file.write(clean + "\n")
                self._file.flush()
            except (OSError, ValueError):
                pass

    def close(self) -> None:
        with self._lock:
            self._file.close()


def run_tool(command: list[str], *, what: str, env: dict, cwd: Path, task: Task | SubTask, sink: LogSink, watch: Path,
             on_line: Callable[[str], None] | None = None, max_seconds: float = MAX_STEP_SECONDS, max_bytes: int = MAX_BUILD_BYTES) -> None:
    """Runs one tool to the end. Cancel, the time cap and the disk cap all stop the whole process tree."""
    argv, flags = low_priority([str(c) for c in command])
    sink.write(f"$ {what}")
    try:
        proc = subprocess.Popen(argv, cwd=cwd, env=env, stdin=subprocess.DEVNULL, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, **flags)
    except OSError as e:
        raise VortexError(f"{what} could not start: {e}") from e
    why: list[str] = []
    errors: deque[str] = deque(maxlen=TAIL_LINES)
    recent: deque[str] = deque(maxlen=TAIL_LINES)

    def guard() -> None:
        started = next_disk = time.monotonic()
        while proc.poll() is None:
            now = time.monotonic()
            if task.cancelled:
                why.append("cancel")
            elif now - started > max_seconds:
                why.append(f"{what} ran longer than the {int(max_seconds / 60)} minute limit, so it was stopped.")
            elif now >= next_disk:
                next_disk = now + DISK_CHECK_SECONDS
                if tree_bytes(watch) > max_bytes:
                    why.append(f"The build used more than {max_bytes // 1024 ** 3} GB of disk, so it was stopped.")
            if why:
                stop_tree(proc, STOP_WAIT)
                return
            time.sleep(0.1)

    threading.Thread(target=guard, name="native-build-guard", daemon=True).start()
    pending = ""

    def take(text: str) -> None:
        line = clean_line(text)
        if not line.strip():
            return
        progress = "Building [" in line
        if not progress:
            sink.write(line)
            recent.append(line)
            if ERROR_LINE.match(line):
                errors.append(line)
        if on_line:
            on_line(line)

    while chunk := proc.stdout.read1(READ_CHUNK) if hasattr(proc.stdout, "read1") else proc.stdout.read(READ_CHUNK):
        pending += chunk.decode("utf-8", "replace")
        *lines, pending = LINE_END.split(pending)
        for line in lines:
            take(line)
    take(pending)
    code = proc.wait()
    if "cancel" in why or task.cancelled:
        raise TaskCancelled("Cancelled")
    if why:
        sink.write(why[0])
        raise BuildRefused(why[0])
    if code != 0:
        detail = redact_text(" | ".join(list(errors)[:4] or list(recent)[-3:]))[:600]
        raise VortexError(f"{what} failed. {detail}".strip())


def require_room(path: Path, need_bytes: int) -> None:
    free = free_bytes(path)
    if free < need_bytes:
        raise FileSystemError(f"This build needs about {need_bytes / 1024 ** 3:.1f} GB of free disk, and there is {free / 1024 ** 3:.1f} GB.")
