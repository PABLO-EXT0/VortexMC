"""The work of an import, after the review: copy into a stage, swap it in, tell Modrinth (opt-in), then "move".

The source is only ever read until the new instance is complete. The move's deletions are the very last step, cover
only files that were copied, and skip a file that changed in the meantime. A cancel or a failure before that leaves the
source as it was and removes the unfinished instance.
"""
from __future__ import annotations

import logging
import shutil
import uuid
from typing import Callable

from ..core.errors import FileSystemError
from ..core.paths import Paths
from ..core.security import safe_join
from ..core.sourcetree import copy_source_file, prune_empty, remove_source_file
from ..core.errors import VortexError
from ..core.tasks import SubTask, Task
from .import_identify import identify
from .import_tree import is_mod_jar
from .instances import Instances

log = logging.getLogger(__name__)

CHECK_EVERY = 64 * 1024 ** 2        # a cancel is noticed inside a big file too
COPY_SHARE, LOOKUP_SHARE, PREPARE_FROM = 0.6, 0.65, 0.7


def _copy_all(root, files: list[dict], stage, task: Task) -> tuple[dict, int]:
    """Copy every file; returns ({mod path: sha1}, files that vanished since the review). A world may be in use, so a
    file that is gone is skipped; anything that looks like tampering stops the whole import."""
    total = max(1, sum(f["size"] for f in files))
    done, since, hashes, missing = 0, 0, {}, 0

    def tick(n: int) -> None:
        nonlocal done, since
        done += n
        since += n
        if since >= CHECK_EVERY:
            since = 0
            task.check_cancelled()
            task.update(COPY_SHARE * min(1.0, done / total), "Copying files")
    for n, f in enumerate(files):
        if n % 50 == 0:
            task.check_cancelled()
            task.update(COPY_SHARE * min(1.0, done / total), f"Copying {f['category']}")
        try:
            sha = copy_source_file(root, f["path"], safe_join(stage, f["path"]), tick=tick)
        except FileNotFoundError:
            missing += 1
            continue
        if is_mod_jar(f["path"]):
            hashes[f["path"]] = sha
    return hashes, missing


def job(paths: Paths, instances: Instances, source: dict, instance: dict, files: list[dict], options: dict, *,
        modrinth=None, store=None, audit=None, done: Callable[[], None] = lambda: None,
        prepare: Callable[[str, Task], dict] | None = None) -> Callable[[Task], dict]:
    root, iid = source["root"], instance["id"]

    def run(task: Task) -> dict:
        stage = paths.tmp_dir / f"import-{uuid.uuid4().hex[:10]}"
        stage.mkdir(parents=True, exist_ok=True)
        try:
            hashes, missing = _copy_all(root, files, stage, task)
            task.check_cancelled()
            game = instances.game_dir(iid)
            shutil.rmtree(game, ignore_errors=True)
            shutil.move(str(stage), game)
        except BaseException as e:
            try:
                instances.delete(iid)
            except Exception:   # noqa: BLE001
                log.warning("Could not remove the unfinished instance %s", iid)
            if isinstance(e, OSError):
                raise FileSystemError(f"Could not copy the instance: {e}") from e
            raise
        finally:
            shutil.rmtree(stage, ignore_errors=True)
            done()
        # From here on the instance exists and is complete: nothing below may undo it.
        found = {"checked": 0, "matched": 0, "failed": False}
        if options.get("identify") and modrinth is not None and store is not None:
            task.update(LOOKUP_SHARE, "Looking up mods on Modrinth")
            found = identify(modrinth, store, instance, hashes)
        prepared, prepare_error = False, ""
        if prepare is not None:
            # Game files and the loader, so the first Play has nothing left to fetch. A failure leaves the imported instance as it is.
            task.update(PREPARE_FROM, "Downloading the game and its loader")
            try:
                prepare(iid, SubTask(task, PREPARE_FROM, 1.0))
                prepared = True
            except VortexError as e:
                if e.code == "cancelled":
                    raise
                prepare_error = e.message[:300]
                log.info("Import of %s is complete, but its game files were not prepared: %s", iid, prepare_error)
        moved, kept = 0, 0
        if options.get("move"):
            task.update(LOOKUP_SHARE, "Removing the original files")
            for f in files:
                if remove_source_file(root, f["path"], f["size"], f["mtime"]):
                    moved += 1
                else:
                    kept += 1
            prune_empty(root, [f["path"] for f in files])
        if audit is not None:
            audit.record("import", kind=source["kind"], label=instance["name"], instance=iid, files=len(files) - missing,
                         args=bool(options.get("use_args")), java=bool(options.get("use_java")), identified=found["matched"],
                         looked_up=bool(options.get("identify")), moved=moved)
        task.update(1.0, f"Imported {instance['name']}")
        task.public = {"instance_id": iid, "files": len(files) - missing, "bytes": sum(f["size"] for f in files), "missing": missing,
                       "identified": found["matched"], "checked": found["checked"], "lookup_failed": found["failed"], "moved": moved, "kept": kept,
                       "prepared": prepared, "prepare_error": prepare_error}
        return task.public
    return run

