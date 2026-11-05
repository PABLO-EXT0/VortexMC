"""One-click fixes for findings. The UI names (instance, finding, fix number); everything else comes from the checker.

Each fix returns {message, undo, task, recheck}:
  undo  None, or what the UI calls to take it back: {kind: enable|disable|change|patch|history, ...}
  task  a task dict when the work takes a while (the UI waits for it, then re-checks)
Nothing here takes raw paths or values from the UI, so a forged request cannot reach outside the checker's own findings.
"""
from __future__ import annotations

import re
from typing import Callable

from ..core.errors import ValidationError
from ..core.tasks import Task, TaskManager
from .health import Health
from .instances import Instances
from .java import JavaManager
from .loader_meta import check_loader
from .loaders import Loaders
from .mod_updates import ModUpdates
from .mods import Mods
from .mojang import Mojang
from .repair import Repair

MAX_PATHS = 40


class Fixes:
    def __init__(self, health: Health, instances: Instances, mods: Mods, mod_updates: ModUpdates, loaders: Loaders, mojang: Mojang,
                 java: JavaManager, repair: Repair, tasks: TaskManager, java_for: Callable, is_active: Callable[[str], bool]):
        self.health, self.instances, self.mods, self.updates = health, instances, mods, mod_updates
        self.loaders, self.mojang, self.java, self.repair = loaders, mojang, java, repair
        self.tasks, self.java_for, self.is_active = tasks, java_for, is_active
        self.horizon_mods, self.trash = None, None   # set in game.py

    def apply(self, instance_id: str, finding_id: str, fix_index: int) -> dict:
        _, fix = self.health.find(instance_id, finding_id, fix_index)
        kind = fix.get("type")
        if kind not in ("find", "horizon_prepare") and self.is_active(instance_id):
            raise ValidationError("Stop the game first")
        handler = getattr(self, f"_{kind}", None)
        if handler is None:
            raise ValidationError("This fix cannot be applied from here")
        return {"recheck": True, "task": None, "undo": None, **handler(instance_id, fix)}

    # --- instant ones ---
    def _paths(self, fix: dict) -> list[str]:
        paths = fix.get("paths")
        if not isinstance(paths, list) or not paths or len(paths) > MAX_PATHS:
            raise ValidationError("Nothing to change")
        return [p for p in paths if isinstance(p, str)]

    def _toggle(self, instance_id: str, fix: dict, enabled: bool) -> dict:
        done = []
        try:
            for path in self._paths(fix):
                self.mods.toggle(instance_id, path, enabled)
                done.append(path)
        except Exception:
            for path in done:   # all or nothing
                self.mods.toggle(instance_id, path, not enabled)
            raise
        word = "on" if enabled else "off"
        return {"message": f"Turned {len(done)} mod{'s' if len(done) != 1 else ''} {word}",
                "undo": {"kind": "enable" if not enabled else "disable", "instance_id": instance_id, "paths": done}}

    def _disable(self, instance_id: str, fix: dict) -> dict:
        return self._toggle(instance_id, fix, False)

    def _enable(self, instance_id: str, fix: dict) -> dict:
        return self._toggle(instance_id, fix, True)

    def _remove(self, instance_id: str, fix: dict) -> dict:
        changes = [self.mods.delete(instance_id, p) for p in self._paths(fix)]
        return {"message": f"Removed {len(changes)} mod{'s' if len(changes) != 1 else ''}",
                "undo": {"kind": "change", "instance_id": instance_id, "change_ids": changes}}

    # --- Horizon. No fix here can compile: `horizon_prepare` only sends the player to the Mods tab and its trust prompt ---
    def _files(self, fix: dict) -> list[str]:
        files = fix.get("files")
        if not isinstance(files, list) or not files or len(files) > MAX_PATHS or not all(isinstance(f, str) for f in files):
            raise ValidationError("Nothing to change")
        return files

    def _horizon_off(self, instance_id: str, fix: dict) -> dict:
        store = self.horizon_mods.native.store(instance_id)
        files = self._files(fix)
        for file in files:
            store.toggle(file, False)
        self.horizon_mods.native.adopt_build(instance_id)
        return {"message": f"Turned {len(files)} mod{'s' if len(files) != 1 else ''} off", "undo": {"kind": "horizon_on", "instance_id": instance_id, "files": files}}

    def _horizon_remove(self, instance_id: str, fix: dict) -> dict:
        items = [self.horizon_mods.remove(instance_id, f, self.trash)["id"] for f in self._files(fix)]
        self.horizon_mods.native.adopt_build(instance_id)
        return {"message": f"Moved {len(items)} file{'s' if len(items) != 1 else ''} to the trash", "undo": {"kind": "trash", "instance_id": instance_id, "ids": items}}

    def _horizon_update(self, instance_id: str, fix: dict) -> dict:
        files = self._files(fix)
        return self._task(instance_id, "Updating Horizon mods", lambda t: self.horizon_mods.update(instance_id, files, t), "Updating")

    def _horizon_install(self, instance_id: str, fix: dict) -> dict:
        ids = [i for i in self._files({"files": fix.get("projects")})]
        return self._task(instance_id, "Installing Horizon mods", lambda t: self.horizon_mods.install(instance_id, ids, t), "Installing")

    def _horizon_prepare(self, instance_id: str, fix: dict) -> dict:
        return {"message": "", "recheck": False, "route": f"#/instance?id={instance_id}&tab=mods"}

    def _find(self, instance_id: str, fix: dict) -> dict:   # opens Discover in the UI; nothing to do here
        return {"message": "", "recheck": False}

    def _patch(self, instance_id: str, field: str, value, message: str) -> dict:
        old = self.instances.get(instance_id).get(field)
        self.instances.update(instance_id, {field: value})
        return {"message": message, "undo": {"kind": "patch", "instance_id": instance_id, "patch": {field: old}}}

    def _clear_java(self, instance_id: str, fix: dict) -> dict:
        return self._patch(instance_id, "java_path", "", "VortexMC will choose the Java")

    def _set_memory(self, instance_id: str, fix: dict) -> dict:
        mb = fix.get("mb")
        if not isinstance(mb, int) or isinstance(mb, bool):
            raise ValidationError("Bad memory size")
        return self._patch(instance_id, "memory_mb", mb, f"Memory set to {mb} MB")

    def _remove_jvm_args(self, instance_id: str, fix: dict) -> dict:
        tokens = [t for t in fix.get("tokens", []) if isinstance(t, str) and t]
        text = self.instances.get(instance_id).get("jvm_args", "")
        for t in tokens:
            text = re.sub(rf"(?<!\S){re.escape(t)}(?!\S)", " ", text)
        return self._patch(instance_id, "jvm_args", " ".join(text.split()), "Removed from the Java arguments")

    # --- the ones that take time ---
    def _task(self, instance_id: str, title: str, work: Callable[[Task], object], message: str, undo: dict | None = None) -> dict:
        name = self.instances.get(instance_id)["name"]
        task = self.tasks.start(f"{title} ({name})", work)
        return {"message": message, "task": task.to_dict(), "undo": undo}

    def _update(self, instance_id: str, fix: dict) -> dict:
        path = fix.get("path")
        if not isinstance(path, str):
            raise ValidationError("Nothing to update")
        return self._task(instance_id, "Updating a mod", lambda t: self.updates.update(instance_id, [path], t),
                          "Updating", {"kind": "history", "instance_id": instance_id})

    def _loader_job(self, instance_id: str, loader: str, title: str) -> dict:
        instance = self.instances.get(instance_id)

        def work(task: Task) -> None:
            vanilla = self.mojang.meta(instance["mc_version"])
            java = self.java_for(instance, vanilla, task, (0.0, 0.05)) if loader in ("forge", "neoforge") else ""
            self.loaders.switch(self.instances, instance, loader, "", java, task)
        return self._task(instance_id, title, work, "Changing the loader. Your config folder is backed up first.")

    def _update_loader(self, instance_id: str, fix: dict) -> dict:
        loader = check_loader(str(fix.get("loader", "")))
        return self._loader_job(instance_id, loader, "Updating the loader")

    def _switch_loader(self, instance_id: str, fix: dict) -> dict:
        loader = check_loader(str(fix.get("loader", "")))
        return self._loader_job(instance_id, loader, "Switching the loader")

    def _set_java(self, instance_id: str, fix: dict) -> dict:
        major = fix.get("major")
        if not isinstance(major, int) or isinstance(major, bool) or not 8 <= major <= 40:
            raise ValidationError("Bad Java version")
        old = self.instances.get(instance_id).get("java_path", "")
        mc = self.instances.get(instance_id)["mc_version"]

        def work(task: Task) -> None:
            found = self.java.ensure(major, self.mojang.meta(mc), task, (0.0, 1.0))
            self.instances.update(instance_id, {"java_path": found["path"]})
        return self._task(instance_id, f"Getting Java {major}", work, f"Switching to Java {major}",
                          {"kind": "patch", "instance_id": instance_id, "patch": {"java_path": old}})

    def _repair(self, instance_id: str, fix: dict) -> dict:
        return self._task(instance_id, "Repairing game files", lambda t: self.repair.verify(instance_id, t), "Repairing")

    def _reinstall_loader(self, instance_id: str, fix: dict) -> dict:
        return self._task(instance_id, "Reinstalling the loader", lambda t: self.repair.reinstall_loader(instance_id, t),
                          "Reinstalling the loader")
