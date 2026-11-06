"""Copy and Move worlds between instances.

The UI sends instance ids and world folder names from a list it was given; the plan is always rebuilt here before
anything runs. Copy goes to `saves/.vortex-transfer-<random>` inside the target, is verified (file list and sizes), then
renamed into place; a failure or cancel deletes that folder and nothing else. Move on one disk is a single rename. Move
across disks copies and verifies, then sends the source to the world trash: nothing is ever hard-deleted, so every
transfer can be undone. Replace sends the existing world to the world trash first (after a backup when asked).
Running instances and worlds whose session.lock is held are refused. Horizon instances take part like any other: they
keep vanilla-format saves in `minecraft/saves` and upgrade an older world in place when it is opened (tested with a 26.2
world, DataVersion 4903 -> 5023). Horizon is pinned to one Minecraft version, so a world newer than that is refused, not
offered with "transfer anyway", and Java mods never carry over into a Horizon world.
"""
from __future__ import annotations

import logging
import os
import re
import shutil
import threading
import time
import uuid
from collections import OrderedDict
from pathlib import Path
from typing import Callable

from ..core.audit import AuditLog
from ..core.errors import ValidationError, VortexError
from ..core.security import safe_join
from ..core.tasks import SubTask
from . import world_copy
from .instances import Instances
from .world_facts import (
    DataVersions,
    flags,
    free_folder,
    level_facts,
    name_taken,
    sanitize_folder,
    session_locked,
    worst,
)
from .world_trash import WorldTrash
from .worlds import Worlds, png_data_url

log = logging.getLogger(__name__)

MODES = ("copy", "move")
CONFLICTS = ("rename", "replace", "skip")
MAX_WORLDS, MAX_TARGETS = 50, 10
STAGE = re.compile(r"^\.vortex-transfer-[a-f0-9]{8}\Z")
UNDO_KEEP, UNDO_TTL = 20, 3600.0
HORIZON_NEWER = "Horizon cannot open a world saved by a newer Minecraft than the one it is built on."


class TransferBlocked(VortexError):
    code = "transfer_blocked"


def _ids(value, what: str, limit: int) -> list[str]:
    if not isinstance(value, list) or not value or len(value) > limit or not all(isinstance(v, str) and 0 < len(v) <= 200 for v in value):
        raise ValidationError(f"Pick between 1 and {limit} {what}")
    return list(dict.fromkeys(value))


class WorldTransfer:
    def __init__(self, instances: Instances, worlds: Worlds, trash: WorldTrash, backups, audit: AuditLog,
                 is_active: Callable[[str], bool], jar_of: Callable[[str], Path],
                 same_volume=world_copy.same_volume, free_space=world_copy.free_space, clock=time.time):
        self.instances, self.worlds, self.trash, self.backups, self.audit = instances, worlds, trash, backups, audit
        self.is_active, self.versions = is_active, DataVersions(jar_of)
        self.same_volume, self.free_space, self.clock = same_volume, free_space, clock
        self._undo: OrderedDict[str, dict] = OrderedDict()
        self._lock = threading.Lock()

    # --- plan ---
    def _instance(self, iid: object) -> dict:
        if not isinstance(iid, str) or len(iid) > 64:
            raise ValidationError("Pick an instance from the list")
        return self.instances.get(iid)

    def plan(self, source_id: str, folders: list, target_ids: list, mode: str) -> dict:
        if mode not in MODES:
            raise ValidationError("mode must be copy or move")
        folders, target_ids = _ids(folders, "worlds", MAX_WORLDS), _ids(target_ids, "instances", MAX_TARGETS)
        if mode == "move" and len(target_ids) != 1:
            raise ValidationError("A world can move to one instance at a time")
        src = self._instance(source_id)
        if source_id in target_ids:
            raise ValidationError("Pick a different instance as the target")
        loader = str(src.get("loader") or "")
        worlds, blocked = [], []
        if self.is_active(source_id):
            blocked.append({"code": "source_running", "instance_id": source_id})
        for name in folders:
            path = self.worlds.path(source_id, name)
            facts = level_facts(path)
            row = {"folder": path.name, "title": facts["name"] or path.name, "version": facts["version"],
                   "data_version": facts["data_version"], "last_played": facts["last_played"], "modded": facts["modded"],
                   "damaged": facts["damaged"], "icon": png_data_url(path / "icon.png"), "size": 0, "files": 0, "problem": ""}
            try:
                s = world_copy.scan(path)
                row["size"], row["files"] = s.bytes, s.count
            except world_copy.WorldLinkError as e:
                row["problem"] = "links"
                blocked.append({"code": "links", "world": path.name, "message": e.message})
            except VortexError as e:
                row["problem"] = "unreadable"
                blocked.append({"code": "unreadable", "world": path.name, "message": e.message})
            if session_locked(path):
                row["problem"] = row["problem"] or "open"
                blocked.append({"code": "world_open", "world": path.name})
            worlds.append(row)
        targets = [self._target_plan(t, src, worlds, mode, loader) for t in target_ids]
        for t in targets:
            blocked += [{"code": c, "instance_id": t["id"]} for c in t["blocked"]]
        return {"mode": mode, "source": {"id": source_id, "name": src.get("name", ""), "mc_version": src.get("mc_version", ""),
                                         "loader": loader}, "worlds": worlds, "targets": targets,
                "total": sum(w["size"] for w in worlds) * (len(targets) if mode == "copy" else 1), "blocked": blocked}

    def _target_plan(self, target_id: str, src: dict, worlds: list[dict], mode: str, loader: str) -> dict:
        inst = self._instance(target_id)
        out = {"id": target_id, "name": inst.get("name", ""), "mc_version": inst.get("mc_version", ""),
               "loader": inst.get("loader") or "", "blocked": [], "worlds": {}, "need": 0, "free": 0, "enough": True}
        horizon = inst.get("type") == "horizon"
        if self.is_active(target_id):
            out["blocked"].append("target_running")
        saves = self.instances.game_dir(target_id) / "saves"
        dv = self.versions.of(str(inst.get("mc_version") or ""))
        moving_whole = mode == "move" and self.same_volume(self.instances.game_dir(src["id"]) / "saves", saves)
        for w in worlds:
            found = flags(w, inst, dv, loader)
            if horizon:
                found = _horizon_flags(found)
            out["worlds"][w["folder"]] = {"flags": found, "worst": worst(found), "conflict": name_taken(saves, sanitize_folder(w["folder"])),
                                          "name": free_folder(saves, w["folder"])}
            out["need"] += 0 if moving_whole else w["size"]
        if horizon and any(f["code"] == "horizon_newer" for r in out["worlds"].values() for f in r["flags"]):
            out["blocked"].append("horizon_newer")
        out["free"] = self.free_space(saves)
        out["enough"] = out["free"] - out["need"] > world_copy.SPACE_MARGIN or out["need"] == 0
        if not out["enough"]:
            out["blocked"].append("no_space")
        return out

    # --- run ---
    def run(self, source_id: str, folders: list, target_ids: list, mode: str, options: dict, task) -> dict:
        conflict = options.get("conflict", "rename")
        if conflict not in CONFLICTS:
            raise ValidationError("conflict must be rename, replace or skip")
        backup_first, accept_risk = options.get("backup_first") is True, options.get("accept_risk") is True
        plan = self.plan(source_id, folders, target_ids, mode)
        if plan["blocked"]:
            raise TransferBlocked(_why(plan["blocked"][0]), details={"blocked": plan["blocked"][:10]})
        if not accept_risk and any(r["worst"] == "red" for t in plan["targets"] for r in t["worlds"].values()):
            raise TransferBlocked("A world is newer than its target's Minecraft version. Confirm to transfer it anyway.",
                                  details={"blocked": [{"code": "newer"}]})
        total = sum(t["need"] for t in plan["targets"]) or 1
        label = ["Copying" if mode == "copy" else "Moving"]
        meter = world_copy.Meter(total, lambda done, speed: task.update(min(done / total, 0.99), world_copy.rate_message(label[0], done, total, speed)))
        task.public = {"pausable": False}
        ops, done, skipped, failed = [], [], [], []
        for t in plan["targets"]:
            for w in plan["worlds"]:
                task.check_cancelled()
                label[0] = f"{'Copying' if mode == 'copy' else 'Moving'} {w['title'][:40]}"
                info = t["worlds"][w["folder"]]
                row = {"folder": w["folder"], "title": w["title"], "target_id": t["id"], "target_name": t["name"]}
                if info["conflict"] and conflict == "skip":
                    skipped.append({**row, "reason": "exists"})
                    continue
                try:
                    op = self._one(source_id, w, t["id"], info, mode, conflict, backup_first, meter, task)
                except VortexError as e:
                    if task.cancelled:
                        raise
                    failed.append({**row, "error": e.message})
                    continue
                ops.append(op)
                done.append({**row, "name": op["name"], "how": op["kind"]})
                self.audit.record("world_transfer", mode=mode, label=w["title"], source=source_id, target=t["id"],
                                  size=w["size"], how=op["kind"], replaced=bool(op.get("replaced")))
        undo_id = self._remember(ops) if ops else ""
        task.update(1.0, f"{len(done)} done")
        return {"mode": mode, "done": done, "skipped": skipped, "failed": failed, "undo_id": undo_id}

    def _one(self, source_id, w, target_id, info, mode, conflict, backup_first, meter, task) -> dict:
        src = self.worlds.path(source_id, w["folder"])
        saves = self.instances.game_dir(target_id) / "saves"
        saves.mkdir(parents=True, exist_ok=True)
        replaced = ""
        name = sanitize_folder(w["folder"])
        if name_taken(saves, name):
            if conflict == "replace":
                existing = safe_join(saves, next(p.name for p in saves.iterdir() if p.name.lower() == name.lower()))
                if session_locked(existing):
                    raise TransferBlocked(f"{existing.name} is open in the game")
                if backup_first and (existing / "level.dat").is_file():
                    self.backups.create_world(target_id, existing.name, SubTask(task, 0, 0))
                replaced = self.trash.put(target_id, existing, reason="replace")["id"]
            else:
                name = free_folder(saves, name)
        dest = safe_join(saves, name)
        if mode == "move" and self.same_volume(src, saves):
            os.rename(src, dest)
            return {"kind": "rename", "source": source_id, "source_folder": src.name, "target": target_id, "name": name, "replaced": replaced}
        self._copy(src, saves, dest, meter, task)
        if mode == "copy":
            return {"kind": "copy", "target": target_id, "name": name, "replaced": replaced}
        trash_id = self.trash.put(source_id, src, reason="move")["id"]
        return {"kind": "move_copy", "source": source_id, "target": target_id, "name": name, "trash_id": trash_id, "replaced": replaced}

    def _copy(self, src: Path, saves: Path, dest: Path, meter, task) -> None:
        plan = world_copy.scan(src)
        stage = safe_join(saves, f".vortex-transfer-{uuid.uuid4().hex[:8]}")
        try:
            world_copy.copy_world(src, stage, plan, meter, task.check_cancelled)
            world_copy.verify(plan, stage)
            if dest.exists():
                raise ValidationError(f"{dest.name} appeared meanwhile. Try again.")
            os.rename(stage, dest)
        except BaseException:
            shutil.rmtree(stage, ignore_errors=True)
            raise

    # --- undo ---
    def _remember(self, ops: list[dict]) -> str:
        with self._lock:
            undo_id = uuid.uuid4().hex[:12]
            self._undo[undo_id] = {"ops": ops, "at": self.clock()}
            while len(self._undo) > UNDO_KEEP:
                self._undo.popitem(last=False)
            return undo_id

    def undo(self, undo_id: object, task) -> dict:
        with self._lock:
            rec = self._undo.get(undo_id) if isinstance(undo_id, str) else None
            if not rec or self.clock() - rec["at"] > UNDO_TTL:
                raise ValidationError("That transfer can no longer be undone from here. Its worlds are in Trash > Worlds if they were replaced.")
            ops = rec["ops"]
        for iid in {o[k] for o in ops for k in ("source", "target") if o.get(k)}:
            if self.is_active(iid):
                raise TransferBlocked("Stop the game first")
        undone = 0
        for op in reversed(ops):
            task.check_cancelled()
            saves = self.instances.game_dir(op["target"]) / "saves"
            dest = safe_join(saves, op["name"])
            if op["kind"] == "rename":
                back = self.instances.game_dir(op["source"]) / "saves"
                os.rename(dest, safe_join(back, free_folder(back, op["source_folder"])))
            elif dest.is_dir():
                self.trash.put(op["target"], dest, reason="undo")
            if op["kind"] == "move_copy":
                self.trash.restore(op["trash_id"], op["source"], "rename")
            if op.get("replaced"):
                self.trash.restore(op["replaced"], op["target"], "rename")
            undone += 1
        with self._lock:
            self._undo.pop(undo_id, None)
        self.audit.record("world_transfer_undo", count=undone)
        return {"undone": undone}

    # --- housekeeping ---
    def sweep(self) -> int:
        """Copies a crash left in a target's saves/.vortex-transfer-*: never renamed into place, so never a world yet."""
        n = 0
        found, _ = self.instances.list()
        for inst in found:
            saves = self.instances.game_dir(inst["id"]) / "saves"
            try:
                stages = [p for p in saves.iterdir() if STAGE.match(p.name) and p.is_dir() and not p.is_symlink()]
            except OSError:
                continue
            for p in stages:
                if self.is_active(inst["id"]):
                    break
                shutil.rmtree(p, ignore_errors=True)
                n += 1
        return n


def _horizon_flags(found: list[dict]) -> list[dict]:
    """Horizon runs one pinned Minecraft and no Java mods: newer is a hard stop, mods are lost rather than needed."""
    out = []
    for f in found:
        if f["code"] == "newer":
            out.append({"level": "red", "code": "horizon_newer"})
        elif f["code"] in ("modded", "modded_same"):
            out.append({"level": "blue", "code": "horizon_mods", "loader": f.get("loader", "")})
        else:
            out.append(f)
    return out


def _why(b: dict) -> str:
    return {"source_running": "Stop the game in the source instance first.",
            "target_running": "Stop the game in the target instance first.",
            "world_open": f"{b.get('world', 'A world')} is open in the game (its session.lock is held).",
            "horizon_newer": HORIZON_NEWER, "no_space": "There is not enough free disk space for this transfer.",
            }.get(b["code"], b.get("message") or "This transfer cannot run right now.")
