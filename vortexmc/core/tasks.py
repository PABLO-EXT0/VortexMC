"""Background tasks with progress + cancellation. Every long operation runs through here."""
from __future__ import annotations

import logging
import threading
import time
import uuid
from typing import Any, Callable

from .errors import NotFoundError, TaskCancelled, VortexError
from .events import EventBus

log = logging.getLogger(__name__)

PROGRESS_INTERVAL = 0.1  # seconds between progress events per task


class Task:
    def __init__(self, name: str, bus: EventBus, cancellable: bool = True):
        self.id = uuid.uuid4().hex[:10]
        self.name = name
        self.cancellable = cancellable
        self.state = "running"  # running | done | error | cancelled
        self.progress: float | None = None  # 0..1, None = indeterminate
        self.message = ""
        self.step = ""   # which stage a launch is in (files | java | command | start); empty for other tasks
        self.error: str | None = None
        self.result: Any = None
        self.public: Any = None    # what the UI may read when the task ends; `result` stays on this side
        self.started = time.time()
        self.finished: float | None = None
        self._bus = bus
        self._cancel = threading.Event()
        self.cancel_mode = ""   # "pause" when the person paused instead of cancelling: downloads keep their progress
        self._last_emit = 0.0

    # --- used by task functions ---
    def update(self, progress: float | None = None, message: str | None = None, step: str | None = None) -> None:
        if progress is not None:
            self.progress = max(0.0, min(1.0, progress))
        if message is not None:
            self.message = message
        changed = step is not None and step != self.step
        if changed:
            self.step = step
        now = time.monotonic()
        if changed or now - self._last_emit >= PROGRESS_INTERVAL:
            self._emit()

    def check_cancelled(self) -> None:
        if self._cancel.is_set():
            raise TaskCancelled("Cancelled")

    @property
    def cancelled(self) -> bool:
        return self._cancel.is_set()

    # --- internals ---
    def _emit(self) -> None:
        self._last_emit = time.monotonic()
        self._bus.emit("task", self.to_dict())

    def _finish(self, state: str, error: str | None = None) -> None:
        self.state, self.error, self.finished = state, error, time.time()
        if state == "done":
            self.progress = 1.0
        self._emit()

    def to_dict(self) -> dict[str, Any]:
        return {"id": self.id, "name": self.name, "state": self.state, "progress": self.progress,
                "message": self.message, "step": self.step, "error": self.error, "cancellable": self.cancellable,
                "started": self.started, "finished": self.finished, "public": self.public}


class SubTask:
    """One stage of a task: reports its 0..1 inside (lo, hi) of the parent, for code that assumes it owns the bar."""

    def __init__(self, task: Task, lo: float, hi: float):
        self._task, self._lo, self._hi = task, lo, hi

    def update(self, progress: float | None = None, message: str | None = None, step: str | None = None) -> None:
        mapped = None if progress is None else self._lo + (self._hi - self._lo) * progress
        self._task.update(mapped, message, step)

    def check_cancelled(self) -> None:
        self._task.check_cancelled()

    @property
    def cancelled(self) -> bool:
        return self._task.cancelled


class TaskManager:
    MAX_FINISHED = 20

    def __init__(self, bus: EventBus):
        self._bus = bus
        self._tasks: dict[str, Task] = {}
        self._lock = threading.Lock()

    def start(self, name: str, fn: Callable[[Task], Any], *, cancellable: bool = True) -> Task:
        task = Task(name, self._bus, cancellable)
        with self._lock:
            self._tasks[task.id] = task
            self._prune()
        task._emit()
        threading.Thread(target=self._run, args=(task, fn), name=f"task-{task.id}", daemon=True).start()
        return task

    def _run(self, task: Task, fn: Callable[[Task], Any]) -> None:
        try:
            task.result = fn(task)
            task._finish("done")
        except TaskCancelled:
            task._finish("cancelled")
        except VortexError as e:
            log.warning("Task %r failed: %s", task.name, e.message)
            task._finish("error", e.message)
        except Exception as e:
            log.exception("Task %r crashed", task.name)
            task._finish("error", f"Unexpected error: {e}")

    def _prune(self) -> None:
        done = sorted((t for t in self._tasks.values() if t.finished), key=lambda t: t.finished or 0)
        for t in done[: max(0, len(done) - self.MAX_FINISHED)]:
            self._tasks.pop(t.id, None)

    def list(self) -> list[dict[str, Any]]:
        with self._lock:
            return [t.to_dict() for t in sorted(self._tasks.values(), key=lambda t: t.started)]

    def get(self, task_id: str) -> Task:
        with self._lock:
            task = self._tasks.get(task_id)
        if task is None:
            raise NotFoundError(f"Unknown task: {task_id}")
        return task

    def shutdown(self, timeout: float = 4.0) -> int:
        """The launcher is closing: stop what is running, keeping downloads resumable. Returns how many did not stop."""
        with self._lock:
            running = [t for t in self._tasks.values() if not t.finished]
        for task in running:
            if task.cancellable:
                task.cancel_mode = "pause"
                task._cancel.set()
        deadline = time.monotonic() + timeout
        while time.monotonic() < deadline and any(not t.finished and t.cancellable for t in running):
            time.sleep(0.05)
        return sum(1 for t in running if not t.finished)

    def cancel(self, task_id: str, mode: str = "") -> bool:
        task = self.get(task_id)
        if task.finished or not task.cancellable:
            return False
        task.cancel_mode = mode
        task._cancel.set()
        return True
