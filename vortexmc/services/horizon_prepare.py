"""Running horizon-prepare and following its progress."""
from __future__ import annotations

import json
import logging
import subprocess
import threading
import time
from collections import deque
from pathlib import Path

from ..core.errors import TaskCancelled, VortexError
from ..core.proc import child_env, stop_tree
from ..core.tasks import SubTask, Task
from .gameproc import spawn_flags

log = logging.getLogger(__name__)
STOP_WAIT = 5.0


def run_preparer(command: list[str], cwd: Path, task: Task | SubTask, span: tuple[float, float]) -> None:
    """Follows `--progress json`: one JSON object per stdout line, human text on stderr."""
    try:
        proc = subprocess.Popen(command, cwd=cwd, stdin=subprocess.DEVNULL, stdout=subprocess.PIPE,
                                stderr=subprocess.PIPE, encoding="utf-8", errors="replace", env=child_env(), **spawn_flags())
    except OSError as e:
        raise VortexError(f"Could not start horizon-prepare: {e}") from e
    tail: deque[str] = deque(maxlen=8)

    def read_errors() -> None:
        for line in proc.stderr:
            tail.append(line.rstrip())

    def watch_cancel() -> None:
        while proc.poll() is None:
            if task.cancelled:
                stop_tree(proc, STOP_WAIT)
                return
            time.sleep(0.2)

    reader = threading.Thread(target=read_errors, name="prepare-err", daemon=True)
    reader.start()
    threading.Thread(target=watch_cancel, name="prepare-cancel", daemon=True).start()
    failure = ""
    for raw in proc.stdout:
        try:
            line = json.loads(raw)
        except ValueError:
            continue
        if not isinstance(line, dict):
            continue
        fraction = line.get("fraction")
        known = isinstance(fraction, (int, float)) and not isinstance(fraction, bool)
        progress = span[0] + (span[1] - span[0]) * float(fraction) if known else None
        message = line.get("message")
        if isinstance(line.get("error"), str):
            failure = line["error"]
        task.update(progress, message if isinstance(message, str) else None)
    code = proc.wait()
    reader.join(2.0)
    if task.cancelled:
        raise TaskCancelled("Cancelled")
    if code != 0:
        log.warning("horizon-prepare exited with %s: %s", code, " | ".join(tail))
        raise VortexError(failure or (tail[-1] if tail else f"horizon-prepare stopped with code {code}"))
