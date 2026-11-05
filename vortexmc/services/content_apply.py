"""Carry out install plans: download to staging, verify, then move into the instance.

Used by single installs, version switches and update-all. Nothing is moved until every file arrived and
verified, and anything that replaces an existing file is first copied into a Change so it can be undone.
A mod that was turned off stays turned off after it is replaced.
"""
from __future__ import annotations

import os
import shutil
import uuid
from pathlib import Path
from typing import Callable

from ..core.errors import ValidationError
from ..core.fsutil import inside
from ..core.paths import Paths
from ..core.tasks import Task
from .content_store import DISABLED, ContentStore
from .downloader import Downloader, Item
from .instances import Instances
from .mod_snapshots import Change, Snapshots

KIND_LABEL = {"mod": "mods", "modpack": "modpack", "resourcepack": "resource packs", "shader": "shaders", "datapack": "data packs",
              "other": "files"}


def _move(src: Path, dst: Path) -> None:
    try:
        os.replace(src, dst)
    except OSError:  # another drive: copy, then drop the staged file
        shutil.copy2(src, dst)
        src.unlink(missing_ok=True)


def _is_off(game: Path, path: str) -> bool:
    plain = inside(game, path)
    return not plain.is_file() and plain.with_name(plain.name + DISABLED).is_file()


def _loader(instance: dict, kind: str) -> str:
    return instance.get("loader", "") if kind == "mod" else ""


class Applier:
    def __init__(self, paths: Paths, dl: Downloader, instances: Instances, store: ContentStore, snaps: Snapshots,
                 host_ok: Callable[[str], bool]):
        self.paths, self.dl, self.instances, self.store, self.snaps, self.host_ok = paths, dl, instances, store, snaps, host_ok
        self.audit = None   # the local audit log, set by GameServices

    def apply(self, instance_id: str, plans: list[dict], task: Task, *, history: str = "", change: Change | None = None,
              span: tuple[float, float] = (0.05, 0.95)) -> int:
        """Install every non-skipped item of the plans. `history` names the undoable change ("" = only if
        something is replaced). A caller that passes its own `change` (a modpack update, which also changes
        other files) commits or discards it itself. Returns the number of files written."""
        todo, seen = [], set()
        for plan in plans:
            for i in plan["items"]:
                if i["action"] != "skip" and i["path"] not in seen:
                    seen.add(i["path"])
                    todo.append((plan["kind"], i))
        if not todo:
            return 0
        for _, i in todo:
            if not self.host_ok(i["file"]["url"]):
                raise ValidationError(f"Refusing to download {i['file']['name']}: the link is not on a trusted download host.")
        game, instance = self.instances.game_dir(instance_id), self.instances.get(instance_id)
        stage = self.paths.tmp_dir / f"content-{uuid.uuid4().hex[:10]}"
        mine = change is None
        try:
            staged = [(k, i, stage / f"{n}-{Path(i['path']).name}") for n, (k, i) in enumerate(todo)]
            kinds = {k for k, _, _ in staged}
            label = f"Downloading {KIND_LABEL[next(iter(kinds))]}" if len(kinds) == 1 else "Downloading"
            self.dl.run([Item(i["file"]["url"], dest, i["file"].get("size"), i["file"].get("sha1"), sha512=i["file"].get("sha512")) for _, i, dest in staged],
                        task, label=label, span=span, thorough=True)
            task.check_cancelled()
            change = change or self.snaps.begin(instance_id, history or "Replaced content")
            added, removed, entries = [], [], {}
            for kind, i, src in staged:
                final = inside(game, i["path"])
                old = i["replaces"]
                for gone in (old, i["path"]):  # keep copies before anything is overwritten or deleted
                    if gone:
                        change.save(gone)
                was_off = any(_is_off(game, p) for p in (old, i["path"]) if p)
                final.parent.mkdir(parents=True, exist_ok=True)
                _move(src, final)
                if old:
                    plain = inside(game, old)
                    plain.unlink(missing_ok=True)
                    plain.with_name(plain.name + DISABLED).unlink(missing_ok=True)
                    removed.append(old)
                final.with_name(final.name + DISABLED).unlink(missing_ok=True)
                if was_off:
                    os.replace(final, final.with_name(final.name + DISABLED))
                added.append(i["path"])
                entries[i["path"]] = {"source": i["source"], "project_id": i["project_id"], "version_id": i["version_id"],
                                      "title": i["title"], "kind": kind, "version": i["version"], "role": i["role"],
                                      "sha1": i["file"].get("sha1"), "size": i["file"].get("size"),
                                      "loader": _loader(instance, kind), "mc_version": instance["mc_version"]}
            self.store.record(instance_id, entries, removed)
            if self.audit is not None:
                self.audit.record("install", instance=instance_id, files=len(entries), replaced=len(removed),
                                  sources=",".join(sorted({e["source"] for e in entries.values()})),
                                  kinds=",".join(sorted({e["kind"] for e in entries.values()})))
            if not mine:
                change.added.extend(added)
            elif history or change.restore:
                change.commit(added)
            else:
                change.discard()
        except BaseException:
            if mine and change:
                change.discard()
            raise
        finally:
            shutil.rmtree(stage, ignore_errors=True)
        return len(todo)
