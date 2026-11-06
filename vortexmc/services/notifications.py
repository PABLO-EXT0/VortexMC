"""The notification center's store: what finished, what needs a look, kept on this computer.

Five kinds: download (a background install finished or failed), update (a newer launcher exists), crash (a game
ended badly, with the analyzer's one-line summary), repair (game files are missing or damaged) and trash (a world in the
world trash leaves tomorrow, was purged, or the world trash is over its limit). At most 50 are kept,
newest first, in `notifications.json`. Nothing here talks to the network.

Titles and bodies can come from untrusted text (instance names, crash reports), so everything is length-capped when it
is added and again when the file is read. A notification carries an `action` the UI turns into a page change, but only
from a fixed list of types: a stored item can never hold a link, a path or a command.
"""
from __future__ import annotations

import logging
import re
import threading
import time
import uuid
from collections import deque
from pathlib import Path
from typing import Any

from ..core.events import EventBus
from ..core.fsutil import read_json, write_json

log = logging.getLogger(__name__)

MAX_ITEMS = 50
KINDS = ("download", "update", "crash", "repair", "trash")
TONES = ("info", "success", "warning", "danger")
ACTIONS = ("analyze", "repair", "view_update", "open_instance", "open_world_trash")     # what the UI knows how to do
NEEDS_INSTANCE = ("analyze", "repair", "open_instance")
TITLE_MAX, BODY_MAX, KEY_MAX, ID_MAX = 120, 280, 96, 64
# Background tasks that fetch or install something. Launching, backups, exports, sign-in and the server do not count.
DOWNLOADS = re.compile(r"^(Installing|Adding|Downloading|Setting up|Changing version|Preparing Horizon|Reinstalling|Updating (?!VortexMC))")


def _text(value: Any, limit: int) -> str:
    return " ".join(str(value).split())[:limit] if isinstance(value, (str, int, float)) else ""


def _action(value: Any) -> dict | None:
    if not isinstance(value, dict) or value.get("type") not in ACTIONS:
        return None
    out = {"type": value["type"]}
    if value["type"] in NEEDS_INSTANCE:
        iid = _text(value.get("instance_id"), ID_MAX)
        if not iid:
            return None
        out["instance_id"] = iid
    return out


def _clean(raw: Any) -> dict | None:
    if not isinstance(raw, dict) or raw.get("kind") not in KINDS:
        return None
    title = _text(raw.get("title"), TITLE_MAX)
    ident = _text(raw.get("id"), ID_MAX)
    if not title or not ident:
        return None
    when = raw.get("time")
    return {"id": ident, "kind": raw["kind"], "title": title, "body": _text(raw.get("body"), BODY_MAX),
            "time": float(when) if isinstance(when, (int, float)) and not isinstance(when, bool) else 0.0,
            "read": raw.get("read") is True, "tone": raw.get("tone") if raw.get("tone") in TONES else "info",
            "key": _text(raw.get("key"), KEY_MAX), "action": _action(raw.get("action"))}


class Notifications:
    def __init__(self, path: Path, bus: EventBus, clock=time.time):
        self.path, self.bus, self._clock = Path(path), bus, clock
        self._lock = threading.RLock()
        self._items: list[dict] | None = None
        self._finished: deque[str] = deque(maxlen=200)    # task ids already reported

    # --- storage ---
    def _load(self) -> list[dict]:
        if self._items is None:
            data = read_json(self.path)
            rows = data.get("items") if isinstance(data, dict) else None
            cleaned = [c for c in (_clean(r) for r in rows) if c] if isinstance(rows, list) else []
            self._items = sorted(cleaned, key=lambda i: -i["time"])[:MAX_ITEMS]
        return self._items

    def _save(self) -> None:
        try:
            write_json(self.path, {"version": 1, "items": self._items})
        except Exception as e:   # a full disk must not break whatever just finished
            log.warning("Could not save notifications: %s", e)

    def _changed(self) -> None:
        self._save()
        self.bus.emit("notifications", self.view())

    # --- reading ---
    def view(self) -> dict:
        with self._lock:
            items = [dict(i) for i in self._load()]
        return {"items": items, "unread": sum(1 for i in items if not i["read"])}

    # --- writing ---
    def add(self, kind: str, title: str, body: str = "", *, tone: str = "info", action: dict | None = None,
            key: str = "", once: bool = False) -> dict | None:
        """Add one. With a key, an unread item with the same key blocks it (once=True: any item with the key does).
        Returns the new item, or None when it was a duplicate or invalid."""
        item = _clean({"id": uuid.uuid4().hex[:12], "kind": kind, "title": title, "body": body, "time": self._clock(),
                       "read": False, "tone": tone, "key": key, "action": action})
        if item is None:
            return None
        with self._lock:
            items = self._load()
            if item["key"] and any(i["key"] == item["key"] and (once or not i["read"]) for i in items):
                return None
            items.insert(0, item)
            del items[MAX_ITEMS:]
            self._changed()
        return dict(item)

    def mark_read(self, ident: str) -> bool:
        with self._lock:
            item = next((i for i in self._load() if i["id"] == ident), None)
            if item is None or item["read"]:
                return False
            item["read"] = True
            self._changed()
            return True

    def mark_all_read(self) -> int:
        with self._lock:
            unread = [i for i in self._load() if not i["read"]]
            for i in unread:
                i["read"] = True
            if unread:
                self._changed()
            return len(unread)

    def dismiss(self, ident: str) -> bool:
        with self._lock:
            items = self._load()
            kept = [i for i in items if i["id"] != ident]
            if len(kept) == len(items):
                return False
            items[:] = kept
            self._changed()
            return True

    def clear(self) -> int:
        with self._lock:
            n = len(self._load())
            if n:
                self._load().clear()
                self._changed()
            return n

    # --- what produces them ---
    def attach(self) -> None:
        self.bus.subscribe(self._on_task, "task")
        self.bus.subscribe(self._on_update, "update")

    def _on_task(self, _name: str, task: Any) -> None:
        try:
            if not isinstance(task, dict) or task.get("state") not in ("done", "error"):
                return
            name, ident = _text(task.get("name"), 100), str(task.get("id"))
            if not DOWNLOADS.match(name):
                return
            with self._lock:
                if ident in self._finished:
                    return
                self._finished.append(ident)
            if task["state"] == "done":
                self.add("download", "Download finished", name, tone="success")
            else:
                self.add("download", "Download failed", f"{name}: {_text(task.get('error'), 160) or 'unknown error'}", tone="danger")
        except Exception:
            log.exception("Could not record a finished task")

    def _on_update(self, _name: str, status: Any) -> None:
        try:
            if isinstance(status, dict) and status.get("state") == "available" and status.get("latest"):
                latest = _text(status["latest"], 40)
                first = next((l for l in str(status.get("notes") or "").splitlines() if l.strip()), "")
                self.add("update", f"VortexMC {latest} is available", first, action={"type": "view_update"},
                         key=f"update:{latest}", once=True)
        except Exception:
            log.exception("Could not record an update")

    def crash(self, instance_id: str, name: str, parsed: dict) -> None:
        """Called by the crash recorder. `parsed` is its summary/culprits/hint, already cleaned."""
        try:
            culprits = [c for c in parsed.get("culprits", []) if isinstance(c, str)][:3]
            body = _text(parsed.get("summary"), 160)
            if culprits:
                body = f"{body} Likely: {', '.join(culprits)}." if body else f"Likely: {', '.join(culprits)}."
            self.add("crash", f"{_text(name, 60) or 'The game'} crashed", body, tone="danger",
                     action={"type": "analyze", "instance_id": instance_id}, key=f"crash:{instance_id}")
        except Exception:
            log.exception("Could not record a crash")

    def repair_suggested(self, instance_id: str, name: str, finding: dict) -> None:
        try:
            self.add("repair", f"Repair suggested for {_text(name, 60)}", _text(finding.get("title"), 160), tone="warning",
                     action={"type": "repair", "instance_id": instance_id}, key=f"repair:{instance_id}")
        except Exception:
            log.exception("Could not record a repair suggestion")
