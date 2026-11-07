"""Small cross-platform helpers (with fallbacks instead of OS-specific assumptions)."""
from __future__ import annotations

import functools
import logging
import os
import shutil
import subprocess
import sys
import webbrowser
from pathlib import Path

from .errors import NotFoundError, VortexError
from .proc import child_env

log = logging.getLogger("vortexmc.osutil")

OPENER_WAIT = 3.0   # seconds; an opener still running by then has handed off (or is the file manager itself)


def desktop_env(environ: dict | None = None) -> dict[str, str]:
    """The environment for the player's own desktop programs (file manager, xdg-open). A frozen Linux build puts its bundle
    first on LD_LIBRARY_PATH (PyInstaller keeps the player's value in LD_LIBRARY_PATH_ORIG); those build-distro libraries
    break system programs, so the player's value goes back. VortexMC's own keys stay out, as for every child."""
    env = child_env(environ)
    if getattr(sys, "frozen", False):
        original = env.pop("LD_LIBRARY_PATH_ORIG", None)
        if original:
            env["LD_LIBRARY_PATH"] = original
        else:
            env.pop("LD_LIBRARY_PATH", None)
    return env


def _openers(path: Path) -> list[list[str]]:
    if sys.platform == "darwin":
        return [["open", str(path)]]
    found = []
    for command in (["xdg-open", str(path)], ["gio", "open", str(path)]):
        exe = shutil.which(command[0])
        if exe:
            found.append([exe, *command[1:]])
    return found


def _run_opener(command: list[str]) -> bool:
    """True once the opener has handed the folder over (exit 0) or is still running it; False when it failed."""
    proc = subprocess.Popen(command, stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL,
                            env=desktop_env(), start_new_session=True)
    try:
        code = proc.wait(timeout=OPENER_WAIT)
    except subprocess.TimeoutExpired:
        return True
    if code != 0:
        log.warning("%s exited with %s", command[0], code)
    return code == 0


def open_path(path: Path) -> None:
    """Open a folder/file in the OS file manager. Fails loudly (with the path) instead of silently doing nothing."""
    path = Path(path)
    if not path.exists():
        raise NotFoundError(f"Folder does not exist: {path}")
    if sys.platform == "win32":
        try:
            os.startfile(str(path))  # type: ignore[attr-defined]
        except OSError as e:
            raise VortexError(f"Could not open the folder automatically ({e}). Path: {path}") from e
        return
    reason = "no file manager opener (xdg-open or gio) was found"
    for command in _openers(path):
        try:
            if _run_opener(command):
                return
            reason = f"{Path(command[0]).name} could not start the file manager"
        except OSError as e:
            reason = str(e)
    raise VortexError(f"Could not open the folder automatically ({reason}). Path: {path}")


def open_url(url: str) -> None:
    """Open a web page in the player's own browser."""
    try:
        opened = webbrowser.open(url)
    except webbrowser.Error as e:
        raise VortexError(f"Could not open the browser ({e}). Go to {url}") from e
    if not opened:
        raise VortexError(f"Could not open the browser. Go to {url}")


@functools.lru_cache(maxsize=1)
def total_memory_mb() -> int | None:
    """Physical RAM in MB, or None when the system will not say (callers then skip memory checks)."""
    try:
        if sys.platform == "win32":
            import ctypes

            class Status(ctypes.Structure):
                _fields_ = [("length", ctypes.c_ulong), ("load", ctypes.c_ulong), ("total", ctypes.c_ulonglong),
                            ("avail", ctypes.c_ulonglong), ("page_total", ctypes.c_ulonglong), ("page_avail", ctypes.c_ulonglong),
                            ("virt_total", ctypes.c_ulonglong), ("virt_avail", ctypes.c_ulonglong), ("ext", ctypes.c_ulonglong)]
            status = Status()
            status.length = ctypes.sizeof(status)
            ctypes.windll.kernel32.GlobalMemoryStatusEx(ctypes.byref(status))  # type: ignore[attr-defined]
            return int(status.total // (1024 * 1024)) or None
        if sys.platform == "darwin":
            out = subprocess.run(["sysctl", "-n", "hw.memsize"], capture_output=True, text=True, timeout=3).stdout
            return int(out.strip()) // (1024 * 1024)
        for line in Path("/proc/meminfo").read_text().splitlines():
            if line.startswith("MemTotal:"):
                return int(line.split()[1]) // 1024
    except (OSError, ValueError, subprocess.SubprocessError, AttributeError):
        return None
    return None
