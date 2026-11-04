"""What the Downloads panel talks to: interrupted downloads, resume, pause, retry, dismiss.

Live downloads are ordinary tasks (progress, speed, ETA and Cancel already show in the task tray). This adds what a
restart needs: at startup anything left `queued`/`active` becomes `interrupted`, and according to the setting
(`downloads.resume`: ask | auto | off) VortexMC resumes it, offers to, or leaves it listed. A resumed download is the
same `Downloader.run` as a first download: HTTP Range from the staged partial file, If-Range with the saved ETag,
hash checked before the file is moved into place.
"""
from __future__ import annotations

import logging
import threading
from typing import Callable

from ..core.audit import AuditLog
from ..core.errors import NotFoundError, ValidationError
from ..core.events import EventBus
from ..core.tasks import TaskManager
from .download_queue import DownloadQueue
from .downloader import Downloader, Item, is_valid

log = logging.getLogger(__name__)
AUTO_DELAY = 4.0       # seconds after start: the window gets the network first


class DownloadCenter:
    def __init__(self, queue: DownloadQueue, downloader: Downloader, tasks: TaskManager, bus: EventBus,
                 settings: Callable[[], dict], audit: AuditLog | None = None):
        self.queue, self.dl, self.tasks, self.bus, self._settings, self.audit = queue, downloader, tasks, bus, settings, audit
        self._timer: threading.Timer | None = None

    # --- startup ---
    def startup(self, delay: float = AUTO_DELAY) -> dict:
        n = self.queue.interrupt_all()
        swept = self.dl.sweep_staging()
        if n:
            log.info("%d unfinished download(s) from the last run", n)
        view = self.view()
        if view["resumable"] and self._settings().get("resume") == "auto":
            self._timer = threading.Timer(delay, self._auto)
            self._timer.daemon = True
            self._timer.start()
        elif n:
            self.bus.emit("downloads", view)
        return {**view, "interrupted": n, "swept": swept}

    def stop(self) -> None:
        if self._timer:
            self._timer.cancel()

    def _auto(self) -> None:
        try:
            self.resume()
        except Exception:
            log.exception("Could not resume downloads")

    # --- views ---
    def view(self) -> dict:
        groups = self.queue.groups()
        idle = [g for g in groups if g["state"] in ("interrupted", "paused", "error")]
        return {"groups": idle, "resumable": sum(1 for g in idle if g["resumable"]),
                "policy": self._settings().get("resume", "ask")}

    # --- actions ---
    def _items(self, group: str | None, include: tuple[str, ...]) -> list[Item]:
        out = []
        for r in self.queue.resumable(group, include=include):
            out.append(Item(r["url"], r["path"], r["size"], **({r["algo"]: r["digest"]} if r["algo"] else {})))
        return out

    def resume(self, group: str | None = None) -> dict | None:
        """Finish interrupted, paused and failed downloads as one task. Returns the task, or None if none can resume."""
        if group is not None and not any(g["group"] == group for g in self.queue.groups()):
            raise NotFoundError("Those downloads are no longer listed")
        items = self._items(group, ("interrupted", "paused", "error"))
        if not items:
            if group is not None:
                raise ValidationError("These downloads cannot continue on their own. Start the install again to finish them.")
            return None
        if self.audit:
            self.audit.record("resume_downloads", files=len(items))

        def run(task):
            todo = []
            for item in items:
                if is_valid(item):
                    self.queue.finish(item.dest)    # it finished after all
                else:
                    todo.append(item)
            task.update(None, f"Resuming {len(todo)} file{'s' if len(todo) != 1 else ''}")
            if todo:
                self.dl.run(todo, task, label="Resuming", owner="Resumed downloads")
            self.bus.emit("downloads", self.view())
            return len(todo)

        started = self.tasks.start("Resuming downloads", run)
        self.bus.emit("downloads", self.view())
        return started.to_dict()

    def pause(self, task_id: str) -> bool:
        """Stop a running download task but keep what it has (a plain Cancel throws the partial files away)."""
        ok = self.tasks.cancel(task_id, "pause")
        self.bus.emit("downloads", self.view())
        return ok

    def dismiss(self, group: str) -> None:
        """Forget a group of downloads and delete its partial files."""
        for r in self.queue.rows():
            if r["group"] == group:
                self.dl.part_path(Item(r["url"], r["path"])).unlink(missing_ok=True)
        self.queue.forget(group)
        self.bus.emit("downloads", self.view())
