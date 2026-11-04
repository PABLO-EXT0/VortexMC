"""Start a fresh copy of VortexMC (after the data folder changed). Argument lists only, never a shell."""
from __future__ import annotations

import subprocess
import sys

from .errors import VortexError


def command(argv: list[str] | None = None, *, frozen: bool | None = None, executable: str | None = None) -> list[str]:
    """The command that starts this launcher again with the arguments it was started with."""
    argv = list(sys.argv if argv is None else argv)
    exe = executable or sys.executable
    if frozen if frozen is not None else bool(getattr(sys, "frozen", False)):
        return [exe, *argv[1:]]
    return [exe, "-m", "vortexmc", *argv[1:]]


def spawn_flags() -> dict:
    if sys.platform == "win32":
        return {"creationflags": subprocess.CREATE_NO_WINDOW | subprocess.CREATE_NEW_PROCESS_GROUP}  # type: ignore[attr-defined]
    return {"start_new_session": True}


def start_new_copy() -> None:
    try:
        subprocess.Popen(command(), stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, **spawn_flags())
    except OSError as e:
        raise VortexError(f"Could not start VortexMC again: {e}. Close it and open it yourself.") from e
