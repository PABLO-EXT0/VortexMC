"""Resource packs from Horizon's registry: `resourcepacks/<name>.zip`, its documented place. Same checks as every registry file
(URL shape, size, SHA-256, signature when the project has a key), then the zip's own structure. Updates are one undoable change.
"""
from __future__ import annotations

import shutil
from pathlib import Path

from ..core.audit import AuditLog
from ..core.errors import VortexError
from ..core.fsutil import replace_file
from ..core.security import hash_file, safe_join
from ..core.tasks import SubTask, Task
from .horizon_browser import blocked, clean
from .horizon_store import ModStore
from .instances import Instances
from .mod_snapshots import Snapshots
from .pack_meta import check_pack_zip
from .pack_scan import RESOURCE_DIR
from .packs import SCOPE, Packs


class HorizonResourcePacks:
    def __init__(self, registry, instances: Instances, snaps: Snapshots, packs: Packs, audit: AuditLog):
        self.registry, self.instances, self.snaps, self.packs, self.audit = registry, instances, snaps, packs, audit

    def _place(self, instance: dict, project: dict, version: dict, task: Task | SubTask) -> tuple[str, dict]:
        path = self.registry._fetch(project, version, task, (0.0, 1.0))
        self.registry.verify_download(path, project, version)
        check_pack_zip(path, "resourcepack")
        game = self.instances.game_dir(instance["id"])
        name = str(version["file"]["name"])
        target = safe_join(game, f"{RESOURCE_DIR}/{name}")
        target.parent.mkdir(parents=True, exist_ok=True)
        staged = target.with_name(f".{name}.part")
        shutil.copyfile(path, staged)
        replace_file(staged, target)
        note = {"source": "registry", "project": project["id"], "version": clean(version.get("version"), 64), "key": project.get("key") or "",
                "sha256": hash_file(target, "sha256")}
        ModStore(game)._note_source(f"{RESOURCE_DIR}/{name}", note)
        return name, note

    def install(self, instance: dict, project: dict, version: dict, task: Task | SubTask) -> dict:
        _, note = self._place(instance, project, version, task)
        self.audit.record("horizon_mod_installed", instance=instance["id"], mod=project["id"], sha256=note["sha256"][:16], source="registry")
        return {"id": project["id"], "kind": "resourcepack", "version": note["version"]}

    def _candidates(self, instance: dict) -> list[dict]:
        game = self.instances.game_dir(instance["id"])
        out = []
        for rel, note in ModStore(game)._sources().items():
            if not rel.startswith(f"{RESOURCE_DIR}/") or not isinstance(note, dict) or not isinstance(note.get("project"), str):
                continue
            found = self.registry.find_file(note["project"], str(note.get("sha256")))
            if found is None:     # not the registry's file: never replaced by id alone
                continue
            project, mine = found
            newest = self.registry._newest(project, str(instance.get("mc_version") or ""))
            versions = self.registry._versions(project)
            if newest is None or newest is mine or versions.index(mine) <= versions.index(newest) or blocked(project, newest):
                continue
            if note.get("key") and note["key"] != project.get("key"):
                continue          # signed with another key: refused, as for mods
            out.append({"path": rel, "kind": "resourcepack", "title": clean(project.get("name"), 120) or project["id"], "version": clean(newest.get("version"), 64),
                        "current": clean(note.get("version"), 64), "downloadable": True, "note": note, "project": project, "latest": newest})
        return out

    def check(self, instance_id: str) -> dict:
        try:
            self.registry.index()
        except VortexError:
            pass                  # the saved index still answers
        rows = self._candidates(self.instances.get(instance_id))
        return {"updates": [{k: r[k] for k in ("path", "kind", "title", "version", "current", "downloadable")} for r in rows], "checked": len(rows), "failed": []}

    def update(self, instance_id: str, pack_ids: list[str], task: Task) -> dict:
        instance = self.instances.get(instance_id)
        wanted = [r for r in self._candidates(instance) if not pack_ids or r["path"] in pack_ids]
        if not wanted:
            return {"updated": 0, "skipped": [], "change_id": ""}
        game = self.instances.game_dir(instance_id)
        label = f"Updated {wanted[0]['title']}" if len(wanted) == 1 else f"Updated {len(wanted)} packs"
        change = self.snaps.begin(instance_id, label)
        change.scope = SCOPE
        renames, added = [], []
        try:
            for n, row in enumerate(wanted):
                change.save(row["path"])
                old = Path(row["path"]).name
                name, _ = self._place(instance, row["project"], row["latest"], SubTask(task, n / len(wanted), (n + 1) / len(wanted)))
                added.append(f"{RESOURCE_DIR}/{name}")
                if name != old:
                    safe_join(game, row["path"]).unlink(missing_ok=True)
                renames.append({"old": old, "new": name, "shader": False, "note": row["note"]})
            self.packs.note_renames(change.dir, renames)
            change.commit(added)
        except BaseException:
            change.discard()
            raise
        for r in renames:
            if r["old"] != r["new"]:
                self.packs.rename(instance, r["old"], r["new"], False)
        return {"updated": len(wanted), "skipped": [], "change_id": change.id}



