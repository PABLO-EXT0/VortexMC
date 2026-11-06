"""World trash: deleted, replaced and moved-away worlds wait here for a set number of days (default 7, 1-30).

Layout `trash/worlds/<id>/world` (the folder) + `meta.json`. Nothing is ever read back from meta.json as a path: an
item lives at `trash/worlds/<checked id>/world`, and a restore goes to `instances/<checked id>/minecraft/saves/<clean
name>` through safe_join. Purging is decided by `deleted_at + retention`: a clock moved backwards never purges early.
A purge first renames the item to `.purging-<id>` (atomic), so a crash half way through is finished on the next start.
The size cap never purges a world by itself: being over it is reported, and the person decides what goes.
"""
from __future__ import annotations

import logging
import math
import os
import re
import shutil
import threading
import time
import uuid
from pathlib import Path
from typing import Callable

from ..core.audit import AuditLog
from ..core.errors import FileSystemError, NotFoundError, ValidationError, VortexError
from ..core.events import EventBus
from ..core.fsutil import read_json, write_json
from ..core.paths import Paths, is_frozen
from ..core.security import safe_join
from . import world_copy
from .instances import ID as INSTANCE_ID
from .instances import Instances
from .trash import remove_tree
from .world_facts import free_folder, level_facts, name_taken, sanitize_folder
from .worlds import png_data_url

log = logging.getLogger(__name__)

FOLDER = "worlds"
ITEM_ID = re.compile(r"^[a-f0-9]{12}\Z")
PURGING = ".purging-"
DAY = 86400.0
SOON = DAY                       # "will be deleted tomorrow"
DEV_SECONDS = "VORTEX_WORLD_TRASH_SECONDS"
REASONS = ("delete", "replace", "move", "undo", "adopted")


class WorldConflict(VortexError):
    code = "world_conflict"


class NoInstance(VortexError):
    code = "world_trash_no_instance"


def _num(v, default: float = 0.0) -> float:
    return float(v) if isinstance(v, (int, float)) and not isinstance(v, bool) and math.isfinite(v) else default


def _text(v, limit: int = 120) -> str:
    return "".join(c for c in v if c.isprintable())[:limit] if isinstance(v, str) else ""


def clean_meta(raw: object, item_id: str) -> dict:
    """meta.json as values we can show and decide on. Paths in it are never used; ids and names are re-checked."""
    m = raw if isinstance(raw, dict) else {}
    iid = m.get("instance_id") if isinstance(m.get("instance_id"), str) and INSTANCE_ID.match(m["instance_id"]) else ""
    dv = m.get("data_version")
    return {"id": item_id, "instance_id": iid, "instance_name": _text(m.get("instance_name"), 80),
            "world_name": _text(m.get("world_name"), 80), "folder": sanitize_folder(m.get("folder")),
            "rel": _text(m.get("rel"), 240), "size": max(0, int(_num(m.get("size")))),
            "data_version": dv if isinstance(dv, int) and not isinstance(dv, bool) and dv > 0 else None,
            "version": _text(m.get("version"), 32), "deleted_at": _num(m.get("deleted_at")),
            "purge_at": _num(m.get("purge_at")), "reason": m.get("reason") if m.get("reason") in REASONS else "delete",
            "state": m.get("state") if m.get("state") in ("moving", "ready") else "ready",
            "notified_soon": m.get("notified_soon") is True,
            "source_pending": m.get("source_pending") if isinstance(m.get("source_pending"), dict) else None}


class WorldTrash:
    def __init__(self, paths: Paths, instances: Instances, audit: AuditLog, settings: Callable[[], dict],
                 bus: EventBus | None = None, is_active: Callable[[str], bool] = lambda _i: False,
                 clock: Callable[[], float] = time.time, same_volume=world_copy.same_volume):
        self.paths, self.instances, self.audit, self._settings = paths, instances, audit, settings
        self.bus, self._active, self.clock, self.same_volume = bus, is_active, clock, same_volume
        self.root = paths.trash_dir / FOLDER
        self._lock = threading.RLock()
        self.notify: Callable[..., None] | None = None     # (title, body, tone, key) -> None, set by AppServices

    # --- settings ---
    @property
    def retention(self) -> float:
        dev = os.environ.get(DEV_SECONDS, "")
        if dev.isdigit() and not is_frozen():          # testing only: a shipped build ignores it
            return float(min(max(int(dev), 60), 30 * int(DAY)))
        days = self._settings().get("keep_days", 7)
        return min(max(int(days) if isinstance(days, int) else 7, 1), 30) * DAY

    @property
    def cap_bytes(self) -> int:
        gb = self._settings().get("max_gb", 50)
        return max(1, int(gb) if isinstance(gb, int) else 50) * 1024 ** 3

    # --- paths (from checked ids only) ---
    def _dir(self, item_id: object) -> Path:
        if not isinstance(item_id, str) or not ITEM_ID.match(item_id):
            raise ValidationError("Bad world trash id")
        path = self.root / item_id
        if path.is_symlink():
            raise ValidationError("That trash item is a link and is left alone")
        return path

    def _saves(self, instance_id: str) -> Path:
        inst = self.instances.get(instance_id)
        if inst.get("type") == "horizon":
            raise ValidationError("Horizon keeps its worlds in its own folder, so worlds cannot be restored into it.")
        return self.instances.game_dir(instance_id) / "saves"

    def due(self, meta: dict) -> float:
        return meta["deleted_at"] + self.retention

    # --- put ---
    def put(self, instance_id: str, folder: Path, reason: str = "delete", task=None) -> dict:
        """Move a world folder (inside an instance's saves) here. Same disk: one rename. Otherwise copy, verify, delete."""
        saves = self._saves(instance_id)
        if folder.is_symlink() or folder.parent.resolve() != saves.resolve() or not folder.is_dir():
            raise ValidationError("Only a world folder inside an instance can go to the world trash")
        inst = self.instances.get(instance_id)
        facts = level_facts(folder)
        size, _ = _size(folder)
        now = self.clock()
        item_id = uuid.uuid4().hex[:12]
        meta = {"id": item_id, "instance_id": instance_id, "instance_name": _text(inst.get("name"), 80),
                "world_name": facts["name"] or folder.name, "folder": folder.name,
                "rel": f"instances/{instance_id}/minecraft/saves/{folder.name}", "size": size,
                "data_version": facts["data_version"], "version": facts["version"], "deleted_at": now,
                "purge_at": now + self.retention, "reason": reason if reason in REASONS else "delete",
                "state": "moving", "notified_soon": False}
        home = self.root / item_id
        with self._lock:
            self.root.mkdir(parents=True, exist_ok=True)
            home.mkdir()
            write_json(home / "meta.json", meta)
            try:
                if self.same_volume(folder, self.root):
                    os.replace(folder, home / "world")
                else:
                    self._copy_in(folder, home, task)
                    meta["source_pending"] = {"instance_id": instance_id, "folder": folder.name}
                    write_json(home / "meta.json", meta)
                    remove_tree(folder)
                    meta.pop("source_pending")
            except (OSError, VortexError) as e:
                shutil.rmtree(home / "world.part", ignore_errors=True)
                if not (home / "world").exists():
                    shutil.rmtree(home, ignore_errors=True)
                if isinstance(e, VortexError):
                    raise
                raise FileSystemError(f"Could not move the world to the trash: {e}") from e
            meta["state"] = "ready"
            write_json(home / "meta.json", meta)
            self.audit.record("world_trash", label=meta["world_name"], size=size, instance=instance_id, reason=meta["reason"])
        self._changed()
        return self._view(clean_meta(meta, item_id))

    def _copy_in(self, folder: Path, home: Path, task) -> None:
        plan = world_copy.scan(folder)
        part = home / "world.part"
        check = task.check_cancelled if task else (lambda: None)
        world_copy.copy_world(folder, part, plan, None, check)
        world_copy.verify(plan, part)
        os.replace(part, home / "world")

    # --- read ---
    def _load(self, item_id: str) -> dict:
        home = self._dir(item_id)
        if not (home / "world").is_dir() or (home / "world").is_symlink():
            raise NotFoundError("That world is no longer in the trash")
        return clean_meta(read_json(home / "meta.json"), item_id)

    def _items(self) -> list[dict]:
        try:
            names = [p.name for p in self.root.iterdir() if ITEM_ID.match(p.name) and p.is_dir() and not p.is_symlink()]
        except OSError:
            return []
        out = []
        for name in names:
            try:
                out.append(self._load(name))
            except (NotFoundError, ValidationError):
                continue
        out.sort(key=lambda m: m["deleted_at"])
        return out

    def _view(self, m: dict) -> dict:
        now, due = self.clock(), self.due(m)
        left = min(max(0.0, due - now), self.retention)       # a clock set back never shows more than the setting
        alive = False
        if m["instance_id"]:
            try:
                alive = self.instances.get(m["instance_id"]).get("type") != "horizon"
            except VortexError:
                alive = False
        return {"id": m["id"], "world_name": m["world_name"] or m["folder"], "folder": m["folder"],
                "instance_id": m["instance_id"], "instance_name": m["instance_name"], "instance_exists": alive,
                "size": m["size"], "data_version": m["data_version"], "version": m["version"],
                "deleted_at": m["deleted_at"], "purge_at": now + left, "seconds_left": left, "reason": m["reason"],
                "icon": png_data_url(self.root / m["id"] / "world" / "icon.png")}

    def list(self) -> list[dict]:
        with self._lock:
            return [self._view(m) for m in reversed(self._items())]

    def stats(self) -> dict:
        items = self._items()
        total, cap = sum(m["size"] for m in items), self.cap_bytes
        early, over = [], total - cap
        for m in items:                                    # oldest first: what would have to go to fit
            if over <= 0:
                break
            early.append(m["id"])
            over -= m["size"]
        return {"count": len(items), "size": total, "max_bytes": cap, "keep_days": max(1, round(self.retention / DAY)),
                "retention_s": self.retention, "over_by": max(0, total - cap), "early": early}

    def would_overflow(self, extra: int) -> dict:
        """What adding `extra` bytes means for the cap: the oldest worlds that would have to go. Nothing is purged."""
        items = self._items()
        over = sum(m["size"] for m in items) + extra - self.cap_bytes
        names, ids = [], []
        for m in items:
            if over <= 0:
                break
            names.append(m["world_name"] or m["folder"])
            ids.append(m["id"])
            over -= m["size"]
        return {"over": bool(ids) or extra > self.cap_bytes, "ids": ids, "names": names[:5]}

    # --- restore ---
    def restore(self, item_id: str, instance_id: str = "", on_conflict: str = "ask") -> dict:
        if on_conflict not in ("ask", "rename", "replace"):
            raise ValidationError("on_conflict must be ask, rename or replace")
        with self._lock:
            meta = self._load(item_id)
            target = instance_id or meta["instance_id"]
            if not target:
                raise NoInstance("The instance this world came from no longer exists. Choose one to restore it into.")
            try:
                saves = self._saves(target)
            except NotFoundError as e:
                raise NoInstance("The instance this world came from no longer exists. Choose one to restore it into.") from e
            if self._active(target):
                raise ValidationError("Stop the game first")
            name, replaced = meta["folder"], ""
            if name_taken(saves, name):
                if on_conflict == "ask":
                    raise WorldConflict(f"A world named {name} already exists there.", details={"name": name})
                if on_conflict == "rename":
                    name = free_folder(saves, name)
                else:
                    existing = safe_join(saves, next(p.name for p in saves.iterdir() if p.name.lower() == name.lower()))
                    replaced = self.put(target, existing, reason="replace")["id"]
            saves.mkdir(parents=True, exist_ok=True)
            dest = safe_join(saves, name)
            src = self.root / item_id / "world"
            try:
                if self.same_volume(src, saves):
                    os.replace(src, dest)
                else:
                    plan = world_copy.scan(src)
                    part = safe_join(saves, f".vortex-transfer-{uuid.uuid4().hex[:8]}")
                    try:
                        world_copy.copy_world(src, part, plan, None, lambda: None)
                        world_copy.verify(plan, part)
                        os.replace(part, dest)
                    finally:
                        shutil.rmtree(part, ignore_errors=True)
            except OSError as e:
                raise FileSystemError(f"Could not restore {meta['world_name']}: {e}") from e
            self._remove(item_id)
            self.audit.record("world_restore", label=meta["world_name"], instance=target, renamed=name != meta["folder"])
        self._changed()
        return {"id": item_id, "name": name, "world_name": meta["world_name"], "instance_id": target,
                "renamed": name != meta["folder"], "replaced_trash_id": replaced}

    # --- purge ---
    def _remove(self, item_id: str) -> None:
        """Rename out of the way first (atomic), then delete. A crash in between is finished by recover()."""
        home = self._dir(item_id)
        gone = self.root / f"{PURGING}{item_id}"
        os.replace(home, gone)
        remove_tree(gone)

    def purge(self, item_ids: list[str], reason: str = "user") -> int:
        n = 0
        with self._lock:
            for item_id in item_ids:
                meta = self._load(item_id)
                self._remove(item_id)
                self.audit.record("world_purge", label=meta["world_name"], size=meta["size"], reason=reason)
                n += 1
        if n:
            self._changed()
        return n

    def empty(self) -> int:
        return self.purge([m["id"] for m in self._items()], "empty")

    # --- time passing ---
    def tick(self) -> dict:
        """Startup and hourly: finish interrupted work, purge what is due, warn a day ahead and when over the cap."""
        self.recover()
        now, purged, warned = self.clock(), [], 0
        with self._lock:
            for m in self._items():
                due = self.due(m)
                if now >= due and now >= m["deleted_at"]:
                    try:
                        self._remove(m["id"])
                    except (OSError, VortexError):
                        log.exception("Could not purge a world from the trash")
                        continue
                    self.audit.record("world_purge", label=m["world_name"], size=m["size"], reason="expired")
                    purged.append(m["world_name"] or m["folder"])
                    continue
                if abs(m["purge_at"] - due) > 1:
                    self._patch(m["id"], purge_at=due)
                if due - now <= SOON and not m["notified_soon"]:
                    self._say(f"{m['world_name'] or m['folder']} will be deleted tomorrow",
                              "It has been in the world trash for a while. Restore it from Trash > Worlds to keep it.",
                              "warning", f"world_trash_soon:{m['id']}")
                    self._patch(m["id"], notified_soon=True)
                    warned += 1
            stats = self.stats()
        if purged:
            one = len(purged) == 1
            self._say(f"{purged[0]} was permanently deleted" if one else f"{len(purged)} worlds were permanently deleted",
                      "Their time in the world trash ran out." if not one else "Its time in the world trash ran out.",
                      "info", "")
            self._changed()
        if stats["over_by"]:
            self._say("The world trash is over its size limit",
                      "Nothing is deleted early. Open Trash > Worlds to choose what goes, or raise the limit in Settings.",
                      "warning", f"world_trash_over:{stats['count']}")
        return {"purged": len(purged), "warned": warned, "over_by": stats["over_by"]}

    def next_event(self) -> float | None:
        """When tick() next has something to do (a purge or a day-ahead notice), as a clock time."""
        times = []
        for m in self._items():
            due = self.due(m)
            times.append(due)
            if not m["notified_soon"]:
                times.append(due - SOON)
        return min(times) if times else None

    def recover(self) -> None:
        """Finish what a crash interrupted: half-done purges, half-done moves in, orphaned item folders."""
        from .world_trash_recover import recover
        recover(self)

    def _patch(self, item_id: str, **fields) -> None:
        home = self._dir(item_id)
        raw = read_json(home / "meta.json")
        if isinstance(raw, dict) and raw.get("id") == item_id:
            raw.update(fields)
            write_json(home / "meta.json", raw)

    def _say(self, title: str, body: str, tone: str, key: str) -> None:
        if self.notify:
            try:
                self.notify(title, body, tone, key)
            except Exception:
                log.exception("Could not add a world trash notice")

    def _changed(self) -> None:
        if self.bus:
            self.bus.emit("world_trash", self.stats())


def _size(folder: Path) -> tuple[int, bool]:
    from .worlds import dir_size
    return dir_size(folder)
