"""The Mods tab of a Horizon instance: every installed mod with what is known about it, updates with rollback, and the registry
browser's installs. Installing or updating never compiles: native mods wait for one prepare run behind the trust gate.
"""
from __future__ import annotations

import logging
from pathlib import Path
from typing import Callable

from ..core.audit import AuditLog
from ..core.errors import ValidationError, VortexError
from ..core.tasks import SubTask, Task
from .horizon_browser import Browser, blocked, clean, image_url
from .horizon_build import groups
from .horizon_compat import capability_lines, check
from .horizon_history import History
from .horizon_native import HorizonNative
from .horizon_store import ModStore, set_enabled
from .instances import Instances

log = logging.getLogger(__name__)
MAX_BATCH = 40


class HorizonMods:
    def __init__(self, native: HorizonNative, instances: Instances, audit: AuditLog, is_active: Callable[[str], bool]):
        self.native, self.instances, self.audit, self.is_active = native, instances, audit, is_active
        self.registry = native.registry
        self.browser, self.history = Browser(self.registry), History(instances)
        self.resource_packs = None   # set by GameServices: registry resource packs go through the Packs page's installer

    # --- reading ---
    def _game(self, instance: dict) -> str:
        return str(instance.get("mc_version") or "")

    def _base_commit(self, instance_id: str) -> str:
        """From the build's name when it has one: this must not reach the network."""
        try:
            short = self.native.base_of(instance_id)["id"].rsplit("-", 1)[-1]
        except VortexError:
            return ""
        return short if len(short) >= 7 and all(c in "0123456789abcdef" for c in short) else ""

    def _update_of(self, store: ModStore, row: dict, game: str) -> dict | None:
        if not row["id"] or not row["sha256"]:
            return None
        found = self.registry.find_file(row["id"], row["sha256"])
        if found is None:      # not a registry file (or a version it dropped): never replace it by id alone
            return None
        project, _ = found
        newest = self.registry._newest(project, game)
        if newest is None or newest["file"].get("sha256") == row["sha256"]:
            return None
        versions = self.registry._versions(project)
        at = next((i for i, v in enumerate(versions) if v["file"].get("sha256") == row["sha256"]), -1)
        if at <= versions.index(newest):
            return None        # newest first: anything else would be a downgrade
        note = store._sources().get(row["file"])
        pinned = note.get("key") if isinstance(note, dict) else None
        changed = bool(pinned) and pinned != project.get("key")
        return {"version": clean(newest.get("version"), 64), "published": clean(newest.get("published"), 10), "changelog": clean(newest.get("changelog"), 6000),
                "blocked": "Its signing key changed, so this update was refused." if changed else (blocked(project, newest) or None)}

    def rows(self, instance: dict, store: ModStore) -> list[dict]:
        rows = store.rows()
        for row in rows:
            path = store.game_dir / row["file"]
            row["signature"] = self.registry.signature_status(row["id"], row["sha256"], path) if row["sha256"] else "unsigned"
            row["revoked"] = self.registry.revoked(row["id"], row["sha256"]) if row["sha256"] else None
        game, base = self._game(instance), self._base_commit(instance["id"])
        pinned = groups([n for _, n, _ in self._on_native(store)])
        split = {m for ids in pinned.values() for m in ids} if len(pinned) > 1 else set()
        for row in rows:
            project = next((p for p in self.registry._projects(False) if p["id"] == row["id"]), None)
            row.update(compat=check(row, game, base, row["id"] in split), update=self._update_of(store, row, game) if not row["error"] else None,
                       listed=project is not None, icon=image_url(project.get("icon")) if project else "", permissions=capability_lines(row["capabilities"]))
        return rows

    @staticmethod
    def _on_native(store: ModStore) -> list:
        try:
            return store.enabled_native()
        except ValidationError:
            return []

    def view(self, instance_id: str) -> dict:
        view = self.native.view(instance_id)
        instance, store = self.native._instance(instance_id)
        view["mods"] = self.rows(instance, store)
        view["history"] = self.history.list(instance_id)[:5]
        return view

    def check_updates(self, instance_id: str) -> dict:
        """A fresh look at the index (at most every ten minutes), then what is newer than what is here."""
        try:
            self.registry.index()
        except VortexError as e:
            log.info("No registry index for the update check: %s", e)
        instance, store = self.native._instance(instance_id)
        rows = [r for r in self.rows(instance, store) if r["update"]]
        return {"updates": [{"file": r["file"], "id": r["id"], "name": r["name"], "kind": r["kind"], "from": r["version"], **r["update"]} for r in rows]}

    def search(self, instance_id: str, query: str, kind: str, category: str, sort: str) -> dict:
        instance, store = self.native._instance(instance_id)
        return self.browser.search(query, kind, category, sort, self._game(instance), store.rows())

    def detail(self, instance_id: str, project_id: str) -> dict:
        instance, store = self.native._instance(instance_id)
        return {**self.browser.detail(project_id, self._game(instance), store.rows()), "channel": instance["horizon_channel"]}

    def reveal(self, instance_id: str, relative: str) -> Path:
        return self.native.store(instance_id).path_of(relative).parent

    # --- installing ---
    def _one(self, instance: dict, store: ModStore, project_id: str, task: Task | SubTask) -> dict:
        project = self.registry.project(project_id)
        version = self.registry._newest(project, self._game(instance))
        if project.get("kind") == "modpack":
            raise ValidationError("Modpacks open their review first")
        if version is None or blocked(project, version):
            raise VortexError(blocked(project, version) if version else "This project has no version for this game")
        if project.get("kind") == "resourcepack":
            return self.resource_packs.install(instance, project, version, task)
        path = self.registry._fetch(project, version, task, (0.0, 1.0))
        info = self.registry.verify(path, project, version)
        store.add(path, {"source": "registry", "project": project_id, "version": info.version, "key": project.get("key") or ""})
        self.audit.record("horizon_mod_installed", instance=instance["id"], mod=info.id, sha256=info.sha256[:16], source="registry")
        return {"id": info.id, "kind": info.kind, "version": info.version}

    def install(self, instance_id: str, project_ids: list[str], task: Task) -> dict:
        """Any number of mods, then at most one prepare run: nothing here builds. All are checked before the first file moves."""
        store = self.native.mod_store(instance_id)
        instance = self.instances.get(instance_id)
        if self.is_active(instance_id):
            raise ValidationError("Stop the game before adding mods")
        for pid in project_ids:
            self.registry.project(pid)
        done = []
        for n, pid in enumerate(project_ids):
            done.append(self._one(instance, store, pid, SubTask(task, n / len(project_ids), (n + 1) / len(project_ids))))
        return {"installed": done, "natives": sum(1 for d in done if d["kind"] == "native"), "ready": self._ready(instance_id, store)}

    def _ready(self, instance_id: str, store: ModStore) -> bool:
        return self.native._status(store, self._on_native(store))["state"] in ("plain", "up_to_date")

    # --- updates ---
    def update(self, instance_id: str, files: list[str] | None, task: Task) -> dict:
        """Everything is downloaded and checked first, so a bad file leaves the instance as it was. One rollback undoes the lot."""
        store = self.native.mod_store(instance_id)
        instance = self.instances.get(instance_id)
        if self.is_active(instance_id):
            raise ValidationError("Stop the game before updating mods")
        rows = [r for r in self.rows(instance, store) if r["update"] and not r["update"]["blocked"] and (files is None or r["file"] in files)]
        if not rows:
            raise ValidationError("Nothing to update")
        fetched = []
        for n, row in enumerate(rows):
            project = self.registry.project(row["id"])
            version = self.registry._newest(project, self._game(instance))
            path = self.registry._fetch(project, version, SubTask(task, 0.8 * n / len(rows), 0.8 * (n + 1) / len(rows)), (0.0, 1.0))
            fetched.append((row, project, self.registry.verify(path, project, version), path))
        change = self.history.begin(instance_id, f"Updated {len(rows)} mod{'s' if len(rows) != 1 else ''}")
        notes = store._sources()
        try:
            for row, project, info, path in fetched:
                change.save(row, notes.get(row["file"]))
                store.add(path, {"source": "registry", "project": project["id"], "version": info.version, "key": project.get("key") or ""})
                if info.kind in ("native", "content"):
                    set_enabled(store.game_dir, info.id, row["enabled"])
        except Exception:
            change.roll_back()
            raise
        change_id = change.commit()
        self.native.adopt_build(instance_id)
        for row, _, info, _ in fetched:
            self.audit.record("horizon_mod_updated", instance=instance_id, mod=info.id, version=info.version, sha256=info.sha256[:16])
        return {"updated": [i.id for _, _, i, _ in fetched], "change_id": change_id, "natives": sum(1 for r, *_ in fetched if r["kind"] == "native"), "ready": self._ready(instance_id, store)}

    def rollback(self, instance_id: str, change_id: str) -> dict:
        self.native.store(instance_id)
        if self.is_active(instance_id):
            raise ValidationError("Stop the game before rolling back")
        label = self.history.undo(instance_id, change_id)
        self.native.adopt_build(instance_id)
        self.audit.record("horizon_mod_rollback", instance=instance_id, change=change_id[:40])
        return {"label": label}

    def remove(self, instance_id: str, relative: str, trash, kind: str = "mod", extra: dict | None = None) -> dict:
        store = self.native.store(instance_id)
        path = store.path_of(relative)
        row = next((r for r in store.rows() if r["file"] == relative), None)
        if self.is_active(instance_id):
            raise ValidationError("Stop the game before removing mods")
        item = trash.put(kind=kind, source=path, label=path.name, instance_id=instance_id, extra=extra)
        store.forget(relative, path, row["id"] if row else "")
        self.audit.record("horizon_mod_removed", instance=instance_id, mod=(row or {}).get("id") or path.stem)
        return item


__all__ = ["HorizonMods", "MAX_BATCH"]
