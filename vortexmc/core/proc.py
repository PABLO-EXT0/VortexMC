"""Child processes: what they inherit, and how to stop one with everything it started."""
from __future__ import annotations

import logging
import os
import signal
import subprocess
import sys

log = logging.getLogger(__name__)

SECRET_PREFIXES = ("VORTEX_", "VORTEXMC_")


def child_env(environ=None) -> dict[str, str]:
    """The environment for games, installers and helpers: VortexMC's own keys stay here, a mod never sees them."""
    env = os.environ if environ is None else environ
    return {k: v for k, v in env.items() if not k.upper().startswith(SECRET_PREFIXES)}


def _signal_group(proc: subprocess.Popen, sig: int) -> None:
    try:
        os.killpg(proc.pid, sig)     # started with start_new_session, so its pid is its group id
    except (ProcessLookupError, PermissionError):
        pass
    except OSError as e:
        log.debug("Could not signal process group %s: %s", proc.pid, e)


def _taskkill(pid: int, force: bool) -> None:
    command = ["taskkill", "/T", *(["/F"] if force else []), "/PID", str(pid)]
    try:
        subprocess.run(command, capture_output=True, timeout=10, check=False,
                       creationflags=getattr(subprocess, "CREATE_NO_WINDOW", 0))
    except (OSError, subprocess.SubprocessError) as e:
        log.debug("taskkill failed: %s", e)


def terminate_tree(proc: subprocess.Popen) -> None:
    """Ask a process and its children to stop. Needs `spawn_flags()` at start so the group exists."""
    if proc.poll() is not None:
        return
    if sys.platform == "win32":
        _taskkill(proc.pid, False)
    else:
        _signal_group(proc, signal.SIGTERM)


def kill_tree(proc: subprocess.Popen) -> None:
    """Stop a process and its children now."""
    if sys.platform == "win32":
        if proc.poll() is None:
            _taskkill(proc.pid, True)
    else:
        _signal_group(proc, signal.SIGKILL)
    try:
        proc.kill()
    except OSError:
        pass


def stop_tree(proc: subprocess.Popen, grace: float) -> None:
    """Ask first, force after `grace` seconds, and always reap it."""
    terminate_tree(proc)
    try:
        proc.wait(grace)
    except subprocess.TimeoutExpired:
        kill_tree(proc)
        try:
            proc.wait(5)
        except subprocess.TimeoutExpired:
            log.warning("Process %s did not stop", proc.pid)
