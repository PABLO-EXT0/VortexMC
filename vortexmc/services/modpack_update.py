"""Updating an installed modpack, or switching it to another version, as one undoable change.

The new pack is compared with the record of what the old one installed (see modpack_state): changed mods are
replaced, mods the pack dropped are removed only if still untouched, and files the player edited or removed are
left alone. Another Minecraft version or loader needs a new instance, so those are refused here.
"""
from __future__ import annotations

import logging
import shutil
import uuid

from ..core.errors import ValidationError
from ..core.fsutil import inside
from ..core.tasks import SubTask, Task
from .content_store import DISABLED
from .modpack_state import RECORD, plan_update, read_record, write_record
from .modpacks import Modpacks, _plans

log = logging.getLogger(__name__)


class ModpackUpdates:
    def __init__(self, packs: Modpacks):
        self.packs = packs

    def _installed(self, instance_id: str) -> tuple[dict, dict]:
        instance = self.packs.instances.get(instance_id)
        if instance.get("type") == "horizon":
            raise ValidationError("Horizon instances do not use modpacks from Modrinth or CurseForge.")
        record = read_record(self.packs.instances.game_dir(instance_id))
        if not record:
            raise ValidationError("This instance was not installed from a modpack.")
        if record.get("source") not in ("modrinth", "curseforge") or not record.get("project_id"):
            raise ValidationError("This pack was installed from a file, so it cannot be updated automatically. Install the newer file as a new instance.")
        return instance, record

    def check(self, instance_id: str) -> dict:
        _, record = self._installed(instance_id)
        versions = self.packs.content.versions(record["source"], record["project_id"], "modpack", "", "", True)
        ready = [v for v in versions if v["downloadable"]]
        latest = next((v for v in ready if v["channel"] == "release"), ready[0] if ready else None)
        mine = next((v for v in versions if v["id"] == record.get("version_id")), None)
        newer = bool(latest and latest["id"] != record.get("version_id") and (not mine or (latest["date"] or "") > (mine["date"] or "")))
        return {"current": {"id": record.get("version_id", ""), "version": record.get("pack_version", "")},
                "latest": {"id": latest["id"], "name": latest["name"], "number": latest["number"], "channel": latest["channel"], "date": latest["date"]} if latest else None,
                "available": newer}

    def update(self, instance_id: str, version_id: str, task: Task) -> dict:
        """Move the instance to `version_id` of its pack (newer or older)."""
        p = self.packs
        if p.is_active(instance_id):
            raise ValidationError("Stop the game first")
        instance, record = self._installed(instance_id)
        if version_id == record.get("version_id"):
            raise ValidationError("The instance is already on that version.")
        game = p.instances.game_dir(instance_id)
        handle, fetch = p.fetch(record["source"], record["project_id"], version_id)
        stage = p.paths.tmp_dir / f"modpack-{uuid.uuid4().hex[:10]}"
        try:
            fetch(SubTask(task, 0.0, 0.2))
            task.update(0.2, "Reading the new version")
            pack, res, entry = p.parsed(handle)
            if pack["mc_version"] != instance["mc_version"] or pack["loader"] != (instance.get("loader") or ""):
                raise ValidationError(f"That version needs Minecraft {pack['mc_version']}"
                                      f"{' with ' + pack['loader'].title() if pack['loader'] else ''}. Install it as a new instance instead; this one keeps its worlds and settings.")
            version, _ = p.loader_version(pack)
            staged = p.stage_overrides(entry["path"], pack["overrides"], stage, task, (0.2, 0.3))
            plan = plan_update(record, res["items"], staged, game)
            label = f"Updated {pack['name']} to {pack['version'] or 'a new version'}"
            change = p.content.snapshots.begin(instance_id, label)
            change.save(RECORD)   # first, so even a failure right away restores the old record
            change.added.append(RECORD)
            try:
                p.merge_overrides(instance_id, plan["write"], change)
                p.applier.apply(instance_id, _plans(plan["install"]), task, change=change, span=(0.3, 0.9))
                for path in plan["remove"]:
                    change.save(path)
                    plain = inside(game, path)
                    plain.unlink(missing_ok=True)
                    plain.with_name(plain.name + DISABLED).unlink(missing_ok=True)
                p.content.store.put(instance_id, {}, plan["remove"])
                written = {o["path"] for o in plan["write"]}
                ov_old = record.get("overrides", {})
                ov = [{"path": o["path"], "sha1": o["sha1"] if o["path"] in written or o["path"] not in ov_old else ov_old[o["path"]]} for o in staged]
                chosen = {i["path"] for i in plan["items"] if i.get("optional")}
                write_record(game, pack=pack, origin={**entry["origin"]}, items=plan["items"], overrides=ov, chosen=chosen, loader_version=version)
                change.commit([])
            except BaseException:
                self._roll_back(instance_id, change)
                raise
            if pack["loader"] and version != instance.get("loader_version"):
                p.instances.set_loader(instance_id, pack["loader"], version)
            kept = plan["kept_changed"] + plan["kept_overrides"]
            summary = (f"{label}: {len(plan['install'])} changed, {len(plan['remove'])} removed"
                       + (f", {kept} of your edits kept" if kept else "") + (f", {len(res['skipped'])} need a manual download" if res["skipped"] else ""))
            task.update(1.0, summary)
            return {"changed": len(plan["install"]), "removed": len(plan["remove"]), "kept": kept, "label": label}
        finally:
            shutil.rmtree(stage, ignore_errors=True)
            p.files.drop(handle)

    def _roll_back(self, instance_id: str, change) -> None:
        """A half-applied update is undone so the instance is never left between two versions."""
        try:
            change.commit([])
            self.packs.content.snapshots.undo(instance_id, change.id)
        except Exception as e:  # noqa: BLE001
            log.warning("Could not roll back the failed update: %s", e)
