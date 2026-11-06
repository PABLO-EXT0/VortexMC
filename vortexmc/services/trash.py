"""Local trash: deleted items are moved here, never hard-deleted, and can be restored.

Layout: `trash/<id>/item` (the moved file or folder) + `trash/<id>/meta.json`. Items expire after `keep_days`; when the
folder grows past `max_mb` the oldest items are purged first. Restore re-checks the original path with `safe_join`,
only under the folders listed in RESTORE_BASES, and never overwrites: a taken name is reported, and the caller can
restore under a new name instead. Every put, restore and purge goes to the audit log (relative paths only).
"""
from __future__ import annotations

import logging
import os
import shutil
import stat
import threading
import time
import uuid
from pathlib import Path
from typing import Any, Callable

from ..core.audit import AuditLog
from ..core.errors import FileSystemError, NotFoundError, ValidationError, VortexError
from ..core.events import EventBus
from ..core.fsutil import read_json, write_json
from ..core.paths import Paths
from ..core.security import safe_join, safe_relative

log = logging.getLogger(__name__)

KINDS = ("mod", "pack", "screenshot", "world", "instance", "file")
RESTORE_BASES = ("instances",)           # where a trashed item may go back to (checked on restore, not just on put)
MAX_EXTRA = 8_000                        # bytes of JSON a service may park with an item (e.g. a content.json entry)
SIZE_STOP = 1 << 50
RESERVED = {"worlds"}                    # trash/worlds belongs to the world trash (world_trash.py)


class TrashConflict(VortexError):
    code = "trash_conflict"


class TooBigForTrash(VortexError):
    code = "trash_too_big"


def tree_size(path: Path, stop_after: int = SIZE_STOP) -> int:
    """Bytes in a file or folder. Links are not followed. Stops counting once `stop_after` is passed."""
    try:
        st = path.lstat()
    except OSError:
        return 0
    if not stat.S_ISDIR(st.st_mode):
        return st.st_size
    total, stack = 0, [path]
    while stack:
        try:
            with os.scandir(stack.pop()) as it:
                for e in it:
                    try:
                        if e.is_symlink():
                            continue
                        if e.is_dir(follow_symlinks=False):
                            stack.append(Path(e.path))
                        else:
                            total += e.stat(follow_symlinks=False).st_size
                    except OSError:
                        continue
        except OSError:
            continue
        if total > stop_after:
            return total
    return total


def remove_tree(path: Path) -> None:
    """Delete a file or folder for good, clearing read-only flags (Windows) when needed."""
    def retry(func, target, _exc):
        try:
            os.chmod(target, stat.S_IWRITE | stat.S_IREAD | stat.S_IEXEC)
            func(target)
        except OSError:
            pass
    if path.is_dir() and not path.is_symlink():
        shutil.rmtree(path, onerror=retry)   # onerror works on every supported Python (onexc needs 3.12)
    else:
        try:
            path.unlink()
        except FileNotFoundError:
            pass
    if path.exists():
        raise FileSystemError(f"Could not remove {path.name}")


def _move(src: Path, dst: Path) -> None:
    try:
        os.replace(src, dst)
    except OSError:
        shutil.move(str(src), str(dst))   # another disk: copy then delete


def _free_name(path: Path) -> Path:
    stem, suffix = (path.name, "") if path.is_dir() else (path.stem, path.suffix)
    for n in range(1, 100):
        label = " (restored)" if n == 1 else f" (restored {n})"
        candidate = path.with_name(f"{stem}{label}{suffix}")
        if not candidate.exists():
            return candidate
    raise TrashConflict("Too many copies of this name already exist")


class Trash:
    def __init__(self, paths: Paths, audit: AuditLog, settings: Callable[[], dict], bus: EventBus | None = None,
                 is_active: Callable[[str], bool] = lambda _i: False):
        self.paths, self.audit, self._settings, self.bus, self._active = paths, audit, settings, bus, is_active
        self.root = paths.trash_dir
        self._lock = threading.RLock()
        self.restorers: dict[str, Callable[[dict, Path, bool], None]] = {}   # kind -> fn(meta, target, renamed)

    # --- settings ---
    @property
    def keep_seconds(self) -> float:
        return max(1, int(self._settings().get("keep_days", 7))) * 86400.0

    @property
    def cap_bytes(self) -> int:
        return max(1, int(self._settings().get("max_mb", 2048))) * 1024 * 1024

    def fits(self, size: int) -> bool:
        return size <= self.cap_bytes

    # --- put ---
    def put(self, *, kind: str, source: Path, label: str, instance_id: str = "",
            extra: dict[str, Any] | None = None) -> dict:
        """Move `source` into the trash. Raises TooBigForTrash when it alone is over the cap (caller offers a real delete)."""
        if kind not in KINDS:
            raise ValidationError(f"Unknown kind: {kind}")
        root = self.paths.root.resolve()
        if source.is_symlink():
            raise ValidationError("Links are not moved to the trash")
        try:
            rel = source.resolve().relative_to(root).as_posix()
        except (OSError, ValueError) as e:
            raise ValidationError("Only items inside the VortexMC data folder can be moved to the trash") from e
        if rel.split("/")[0] not in RESTORE_BASES:
            raise ValidationError("That folder is not kept in the trash")
        if not source.exists():
            raise NotFoundError("That item is already gone")
        size = tree_size(source, self.cap_bytes + 1)
        if size > self.cap_bytes:
            raise TooBigForTrash("This is bigger than the trash allows. Raise the trash limit in Settings or delete it for good.",
                                 details={"size": size, "cap": self.cap_bytes})
        meta = {"id": uuid.uuid4().hex[:12], "kind": kind, "label": str(label)[:120], "rel": rel,
                "is_dir": source.is_dir(), "size": size, "trashed_at": time.time(), "instance_id": str(instance_id)[:64]}
        if extra:
            blob = repr(extra)
            if len(blob) > MAX_EXTRA:
                raise ValidationError("Too much data to keep with the item")
            meta["extra"] = extra
        folder = self.root / meta["id"]
        with self._lock:
            try:
                folder.mkdir(parents=True)
                write_json(folder / "meta.json", meta)
                _move(source, folder / "item")
            except (OSError, FileSystemError) as e:
                shutil.rmtree(folder, ignore_errors=True)
                raise FileSystemError(f"Could not move {meta['label']} to the trash: {e}") from e
            self.audit.record("trash", kind=kind, label=meta["label"], size=size, instance=meta["instance_id"])
            self.enforce(keep=meta["id"])
        self._changed()
        return self._view(meta)

    # --- read ---
    def _read(self, item_id: object) -> dict:
        if not isinstance(item_id, str) or not item_id.isalnum() or len(item_id) > 24:
            raise ValidationError("Bad trash id")
        meta = read_json(self.root / item_id / "meta.json")
        if not isinstance(meta, dict) or meta.get("id") != item_id or not (self.root / item_id / "item").exists():
            raise NotFoundError("That item is no longer in the trash")
        return meta

    def _all(self) -> list[dict]:
        out = []
        try:
            folders = [d for d in self.root.iterdir() if d.is_dir() and d.name not in RESERVED]
        except OSError:
            return []
        for d in folders:
            meta = read_json(d / "meta.json")
            if isinstance(meta, dict) and meta.get("id") == d.name and (d / "item").exists():
                out.append(meta)
        out.sort(key=lambda m: m.get("trashed_at", 0))
        return out

    def _view(self, meta: dict) -> dict:
        trashed = float(meta.get("trashed_at") or 0)
        rel = str(meta.get("rel", ""))
        return {"id": meta["id"], "kind": meta.get("kind", "file"), "label": str(meta.get("label", "")),
                "original": rel, "size": int(meta.get("size") or 0), "trashed_at": trashed,
                "expires_at": trashed + self.keep_seconds, "instance_id": str(meta.get("instance_id", "")),
                "is_dir": bool(meta.get("is_dir"))}

    def list(self) -> list[dict]:
        with self._lock:
            return [self._view(m) for m in reversed(self._all())]

    def stats(self) -> dict:
        items = self._all()
        return {"count": len(items), "size": sum(int(m.get("size") or 0) for m in items),
                "keep_days": int(self.keep_seconds // 86400), "max_bytes": self.cap_bytes}

    # --- restore ---
    def _target(self, meta: dict) -> Path:
        rel = safe_relative(meta.get("rel"))
        if rel.split("/")[0] not in RESTORE_BASES:
            raise ValidationError("This item cannot be restored to that place")
        return safe_join(self.paths.root, rel)

    def restore(self, item_id: str, on_conflict: str = "ask") -> dict:
        if on_conflict not in ("ask", "copy"):
            raise ValidationError("on_conflict must be ask or copy")
        with self._lock:
            meta = self._read(item_id)
            target = self._target(meta)
            instance_id = str(meta.get("instance_id", ""))
            if instance_id and self._active(instance_id):
                raise ValidationError("Stop the game first")
            if meta.get("kind") != "instance":
                home = safe_join(self.paths.root, "/".join(safe_relative(meta["rel"]).split("/")[:2]))
                if not home.is_dir():
                    raise NotFoundError("The instance this came from no longer exists, so it cannot be put back")
            renamed = False
            if target.exists() or target.is_symlink():
                if on_conflict == "ask":
                    raise TrashConflict(f"{target.name} already exists. Restore it under a new name?",
                                        details={"name": target.name})
                target, renamed = _free_name(target), True
            try:
                target.parent.mkdir(parents=True, exist_ok=True)
                _move(self.root / meta["id"] / "item", target)
            except OSError as e:
                raise FileSystemError(f"Could not restore {meta.get('label', 'the item')}: {e}") from e
            hook = self.restorers.get(str(meta.get("kind")))
            if hook:
                try:
                    hook(meta, target, renamed)
                except Exception:   # the files are back; a failed bookkeeping step must not undo that
                    log.exception("Restore hook failed for %s", meta.get("kind"))
            shutil.rmtree(self.root / meta["id"], ignore_errors=True)
            self.audit.record("restore", kind=meta.get("kind"), label=meta.get("label"), size=meta.get("size"),
                              instance=instance_id, renamed=renamed)
        self._changed()
        return {"id": item_id, "label": str(meta.get("label", "")), "renamed": renamed, "name": target.name,
                "instance_id": instance_id, "kind": meta.get("kind")}

    # --- purge ---
    def _purge(self, meta: dict, reason: str) -> None:
        remove_tree(self.root / meta["id"])
        self.audit.record("purge", kind=meta.get("kind"), label=meta.get("label"), size=meta.get("size"), reason=reason)

    def purge(self, item_id: str) -> None:
        """Delete one item for good (the caller has already asked the person)."""
        with self._lock:
            self._purge(self._read(item_id), "user")
        self._changed()

    def empty(self) -> int:
        with self._lock:
            items = self._all()
            for m in items:
                self._purge(m, "empty")
            self.audit.record("empty", count=len(items), size=sum(int(m.get("size") or 0) for m in items))
        self._changed()
        return len(items)

    def enforce(self, keep: str = "") -> int:
        """Purge expired items, then the oldest ones while the folder is over its cap. Returns how many went."""
        gone = 0
        with self._lock:
            now, cap = time.time(), self.cap_bytes
            items = self._all()
            for m in list(items):
                if m["id"] != keep and now - float(m.get("trashed_at") or 0) > self.keep_seconds:
                    self._purge(m, "expired")
                    items.remove(m)
                    gone += 1
            total = sum(int(m.get("size") or 0) for m in items)
            for m in list(items):     # oldest first
                if total <= cap:
                    break
                if m["id"] == keep:
                    continue
                self._purge(m, "size limit")
                total -= int(m.get("size") or 0)
                gone += 1
            self._sweep_orphans(keep)
        if gone:
            self._changed()
        return gone

    def _sweep_orphans(self, keep: str) -> None:
        """Folders with no readable meta (a crash half-way through a move) hold nothing we can describe or restore."""
        try:
            folders = [d for d in self.root.iterdir() if d.is_dir() and d.name != keep and d.name not in RESERVED]
        except OSError:
            return
        for d in folders:
            meta = read_json(d / "meta.json")
            try:
                orphan = not (isinstance(meta, dict) and meta.get("id") == d.name) and time.time() - d.stat().st_mtime > 3600
            except OSError:
                continue
            if orphan:
                shutil.rmtree(d, ignore_errors=True)

    def _changed(self) -> None:
        if self.bus:
            self.bus.emit("trash", self.stats())
