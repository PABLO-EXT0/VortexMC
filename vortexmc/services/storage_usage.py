"""Where the disk space goes: VortexMC's own folders, each instance, and every world, biggest first.

Read-only. Nothing here deletes, moves or opens anything for writing. Links are never followed, and a folder with more
files than `FILE_LIMIT` is reported as "at least" so one huge world cannot stall the page. Names read from disk
(instance names, world titles) are untrusted text: capped and stripped of control characters before they leave.
"""
from __future__ import annotations

import logging
import os
import shutil
import time
from pathlib import Path

from ..core.paths import Paths
from .instances import Instances
from .worlds import MAX_WORLDS, read_level

log = logging.getLogger(__name__)

FILE_LIMIT = 400_000       # per folder; past this the size is "at least"
TOP_WORLDS = 30
NAME_LIMIT = 80
# Order is the order the page draws them in. `worlds` and `instances` come from the instance scan, the rest from folders.
FOLDER_KEYS = ("runtimes", "shared", "horizon", "backups", "cache", "tmp", "logs")


def measure(path: Path, limit: int = FILE_LIMIT, skip: frozenset[str] = frozenset()) -> tuple[int, bool]:
    """(bytes, complete) for a folder or file. Links are not followed; `skip` holds absolute folder paths to leave out."""
    try:
        if path.is_symlink():
            return 0, True
        if path.is_file():
            return path.stat().st_size, True
    except OSError:
        return 0, True
    total, seen, stack = 0, 0, [str(path)]
    while stack:
        here = stack.pop()
        if here in skip:
            continue
        try:
            with os.scandir(here) as it:
                for e in it:
                    try:
                        if e.is_symlink():
                            continue
                        if e.is_dir(follow_symlinks=False):
                            stack.append(e.path)
                        elif e.is_file(follow_symlinks=False):
                            seen += 1
                            if seen > limit:
                                return total, False
                            total += e.stat(follow_symlinks=False).st_size
                    except OSError:
                        continue
        except OSError:
            continue
    return total, True


def _text(value: object, fallback: str) -> str:
    clean = "".join(c for c in value if c.isprintable())[:NAME_LIMIT].strip() if isinstance(value, str) else ""
    return clean or fallback


class StorageUsage:
    def __init__(self, paths: Paths, instances: Instances):
        self.paths, self.instances = paths, instances

    def _folder(self, key: str) -> Path:
        p = self.paths
        return {"runtimes": p.runtimes_dir, "shared": p.shared_dir, "horizon": p.root / "horizon", "backups": p.backups_dir,
                "cache": p.cache_dir, "tmp": p.tmp_dir, "logs": p.logs_dir}[key]

    def _instance(self, folder: Path, names: dict[str, str]) -> tuple[dict, list[dict]]:
        saves = folder / "minecraft" / "saves"
        worlds: list[dict] = []
        if saves.is_dir() and not saves.is_symlink():
            try:
                children = sorted(saves.iterdir())[:MAX_WORLDS]
            except OSError:
                children = []
            for d in children:
                try:
                    if d.is_symlink() or not d.is_dir() or not (d / "level.dat").is_file():
                        continue
                except OSError:
                    continue
                size, exact = measure(d)
                info = read_level(d)
                worlds.append({"instance_id": folder.name, "instance_name": names.get(folder.name, folder.name), "folder": _text(d.name, "?"),
                               "title": _text(info.get("title"), _text(d.name, "?")), "size": size, "exact": exact,
                               "last_played": info.get("last_played"), "damaged": bool(info.get("damaged"))})
        other, other_exact = measure(folder, skip=frozenset({str(saves)}))
        w_size = sum(w["size"] for w in worlds)
        row = {"id": folder.name, "name": names.get(folder.name, folder.name), "size": other + w_size, "worlds_size": w_size,
               "world_count": len(worlds), "exact": other_exact and all(w["exact"] for w in worlds)}
        return row, worlds

    def report(self) -> dict:
        """The numbers behind Settings > Storage > Disk usage."""
        started = time.monotonic()
        p = self.paths
        listed, _broken = self.instances.list()
        names = {i["id"]: _text(i.get("name"), str(i.get("id"))) for i in listed if isinstance(i.get("id"), str)}
        rows, worlds = [], []
        if p.instances_dir.is_dir():
            for d in sorted(p.instances_dir.iterdir()):
                try:
                    if d.is_symlink() or not d.is_dir():
                        continue
                except OSError:
                    continue
                row, found = self._instance(d, names)
                rows.append(row)
                worlds += found
        rows.sort(key=lambda r: -r["size"])
        worlds.sort(key=lambda w: -w["size"])
        parts = {k: measure(self._folder(k)) for k in FOLDER_KEYS}
        trash_all, trash_exact = measure(p.trash_dir)
        world_trash, wt_exact = measure(p.trash_dir / "worlds")
        known = {self._folder(k).name for k in FOLDER_KEYS} | {p.instances_dir.name, p.trash_dir.name}
        other, other_exact = 0, True
        try:
            for e in os.scandir(p.root):
                if e.name in known:
                    continue
                size, exact = measure(Path(e.path))
                other, other_exact = other + size, other_exact and exact
        except OSError:
            pass
        worlds_total = sum(r["worlds_size"] for r in rows)
        instances_total = sum(r["size"] for r in rows) - worlds_total
        cats = [("worlds", worlds_total, all(r["exact"] for r in rows)), ("instances", instances_total, all(r["exact"] for r in rows)),
                *((k, parts[k][0], parts[k][1]) for k in FOLDER_KEYS),
                ("trash", max(0, trash_all - world_trash), trash_exact), ("world_trash", world_trash, wt_exact), ("other", other, other_exact)]
        categories = [{"key": k, "size": s, "exact": x} for k, s, x in cats]
        try:
            disk = shutil.disk_usage(p.root)
            free, disk_total = disk.free, disk.total
        except OSError:
            free = disk_total = None
        return {"total": sum(c["size"] for c in categories), "exact": all(c["exact"] for c in categories),
                "free": free, "disk_total": disk_total, "categories": categories, "instances": rows,
                "worlds": worlds[:TOP_WORLDS], "world_count": len(worlds), "more_worlds": max(0, len(worlds) - TOP_WORLDS),
                "seconds": round(time.monotonic() - started, 2), "scanned_at": time.time()}
