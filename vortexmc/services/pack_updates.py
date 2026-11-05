"""Updates, version switches and installs that go through the Discover pipeline: staged, hash-checked, one undoable change."""
from __future__ import annotations

from pathlib import Path

from ..core.errors import ValidationError, VortexError
from ..core.tasks import Task
from .content import Content
from .mod_updates import ModUpdates
from .pack_engines import IRIS_SLUG
from .pack_horizon import HorizonResourcePacks
from .packs import SCOPE, Packs

KINDS = ("resourcepack", "shader")
SHADER = "shader"


class PackUpdates:
    def __init__(self, content: Content, updates: ModUpdates, packs: Packs, horizon: HorizonResourcePacks):
        self.content, self.updates, self.packs, self.horizon = content, updates, packs, horizon

    def _on_horizon(self, instance_id: str) -> bool:
        return self.packs.instances.get(instance_id).get("type") == "horizon"

    def check(self, instance_id: str) -> dict:
        if self._on_horizon(instance_id):
            return self.horizon.check(instance_id)
        return self.updates.check(instance_id, KINDS)

    def _apply(self, instance_id: str, plans: list[dict], label: str, task: Task) -> dict:
        instance = self.packs.instances.get(instance_id)
        change = self.content.snapshots.begin(instance_id, label)
        change.scope = SCOPE
        renames = [{"old": Path(i["replaces"]).name, "new": Path(i["path"]).name, "shader": p["kind"] == SHADER}
                   for p in plans for i in p["items"] if i["action"] != "skip" and i["replaces"]]
        try:
            self.content.applier.apply(instance_id, plans, task, change=change)
            self.packs.note_renames(change.dir, renames)
            change.commit([])
        except BaseException:
            change.discard()
            raise
        for r in renames:
            self.packs.rename(instance, r["old"], r["new"], r["shader"])
        return {"change_id": change.id, "label": label}

    def update(self, instance_id: str, pack_ids: list[str], task: Task) -> dict:
        """The chosen packs, or every pack with an update when `pack_ids` is empty. Anything that needs a decision is left out and named."""
        if self.packs.is_active(instance_id):
            raise ValidationError("Stop the game first")
        if self._on_horizon(instance_id):
            task.public = self.horizon.update(instance_id, pack_ids, task)
            return task.public
        task.update(0.02, "Looking for updates")
        wanted = [u for u in self.check(instance_id)["updates"] if u["downloadable"] and (not pack_ids or u["path"] in pack_ids)]
        if not wanted:
            task.update(1.0, "Everything is up to date")
            task.public = {"updated": 0, "skipped": [], "change_id": ""}
            return task.public
        plans, skipped = [], []
        for u in wanted:
            task.check_cancelled()
            try:
                plan = self.content.plan(instance_id, u["source"], u["project_id"], u["kind"], u["version_id"])
            except VortexError as e:
                skipped.append({"title": u["title"], "reason": e.message})
                continue
            problem = next((p for p in plan["problems"] if p["level"] in ("blocking", "warning")), None)
            if problem:
                skipped.append({"title": u["title"], "reason": problem["message"]})
            else:
                plans.append(plan)
        if not plans:
            raise ValidationError(skipped[0]["reason"] if skipped else "Nothing could be updated")
        label = f"Updated {wanted[0]['title']}" if len(plans) == 1 else f"Updated {len(plans)} packs"
        done = self._apply(instance_id, plans, label, task)
        task.update(1.0, label)
        task.public = {"updated": len(plans), "skipped": skipped, "change_id": done["change_id"]}
        return task.public

    def switch(self, instance_id: str, pack_id: str, version_id: str, force: bool, task: Task) -> dict:
        """Another build of a pack, older or newer. Undoable."""
        if self.packs.is_active(instance_id):
            raise ValidationError("Stop the game first")
        entry = self.content.store.read(instance_id).get(pack_id)
        if not entry or entry.get("kind") not in KINDS or not entry.get("project_id"):
            raise ValidationError("Only packs installed through VortexMC can switch version")
        plan = self.content.plan(instance_id, entry["source"], entry["project_id"], entry["kind"], version_id)
        blocking = next((p for p in plan["problems"] if p["level"] == "blocking"), None)
        if blocking:
            raise ValidationError(blocking["message"])
        warning = next((p for p in plan["problems"] if p["level"] == "warning"), None)
        if warning and not force:
            raise ValidationError(warning["message"])
        done = self._apply(instance_id, [plan], f"Changed version of {entry.get('title') or pack_id}", task)
        task.public = {"change_id": done["change_id"]}
        return task.public

    def install_engine(self, instance_id: str, task: Task) -> dict:
        """Iris, and Sodium through its declared dependency: the normal planner, host check and hash check. Never forced."""
        instance = self.packs.instances.get(instance_id)
        if self.packs.engines.detect(instance)["offer"] != "iris":
            raise ValidationError("Iris does not fit this instance")
        if self.packs.is_active(instance_id):
            raise ValidationError("Stop the game first")
        task.update(0.02, "Looking up Iris")
        plan = self.content.plan(instance_id, "modrinth", IRIS_SLUG, "mod")
        problem = next((p for p in plan["problems"] if p["level"] in ("blocking", "warning")), None)
        if problem:
            raise ValidationError(problem["message"])
        count = self.content.applier.apply(instance_id, [plan], task, history="Added Iris")
        task.update(1.0, f"Added {count} mods")
        task.public = {"added": count}
        return task.public
