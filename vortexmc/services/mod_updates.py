"""Which installed mods have a newer build, and updating them (all, or chosen ones) as one undoable change."""
from __future__ import annotations

import logging
from concurrent.futures import ThreadPoolExecutor
from typing import Any

from ..core.errors import ValidationError, VortexError
from ..core.tasks import Task
from .content import Content
from .content_store import on_disk
from .content_types import loaders_for, pick_best
from .mods import Mods

log = logging.getLogger(__name__)
WORKERS = 6


class ModUpdates:
    def __init__(self, content: Content, mods: Mods):
        self.content, self.mods = content, mods

    def _candidate(self, instance: dict, path: str, entry: dict) -> dict | None:
        client = self.content.clients.get(entry.get("source"))
        pid = entry.get("project_id")
        if client is None or not pid:
            return None
        kind = entry.get("kind", "mod")
        loaders = loaders_for(kind, instance.get("loader", ""))
        versions = client.versions(pid, instance["mc_version"], loaders)
        best = pick_best(versions, instance["mc_version"], loaders)
        if not best or best["id"] == entry.get("version_id"):
            return None
        mine = next((v for v in versions if v["id"] == entry.get("version_id")), None)
        if mine and (mine.get("date") or "") >= (best.get("date") or ""):
            return None  # what is installed is as new (or newer, e.g. a chosen beta)
        return {"path": path, "kind": kind, "title": entry.get("title") or path, "source": entry["source"], "project_id": pid,
                "version_id": best["id"], "version": best["number"] or best["name"], "current": entry.get("version", ""),
                "channel": best["channel"], "downloadable": best["downloadable"]}

    def check(self, instance_id: str, kinds: tuple[str, ...] = ("mod",)) -> dict:
        instance = self.mods._instance(instance_id)
        game = self.mods.instances.game_dir(instance_id)
        tracked = [(p, e) for p, e in self.mods.store.read(instance_id).items()
                   if e.get("kind") in kinds and on_disk(game, p)]

        def one(item: tuple[str, dict]) -> tuple[str, Any]:
            try:
                return item[0], self._candidate(instance, *item)
            except VortexError as e:
                return item[0], e

        found, failed = [], []
        with ThreadPoolExecutor(max_workers=WORKERS) as pool:
            for path, outcome in pool.map(one, tracked):
                if isinstance(outcome, VortexError):
                    failed.append({"path": path, "message": outcome.message})
                elif outcome:
                    found.append(outcome)
        return {"updates": found, "checked": len(tracked), "failed": failed}

    def update(self, instance_id: str, paths: list[str], task: Task) -> dict:
        """Update the chosen mods (all with an update when `paths` is empty). One undoable change."""
        self.mods._idle(instance_id)
        task.update(0.02, "Looking for updates")
        wanted = [u for u in self.check(instance_id)["updates"] if (not paths or u["path"] in paths) and u["downloadable"]]
        if not wanted:
            task.update(1.0, "Everything is up to date")
            return {"updated": 0, "skipped": []}
        plans, skipped = [], []
        for n, u in enumerate(wanted):
            task.check_cancelled()
            task.update(0.02 + 0.08 * n / len(wanted), f"Checking {u['title']}")
            try:
                plan = self.content.plan(instance_id, u["source"], u["project_id"], "mod", u["version_id"])
            except VortexError as e:
                skipped.append({"title": u["title"], "reason": e.message})
                continue
            problems = [p for p in plan["problems"] if p["level"] in ("blocking", "warning")]
            if problems:  # anything needing a decision is left for the person to do one by one
                skipped.append({"title": u["title"], "reason": problems[0]["message"]})
                continue
            plans.append(plan)
        if not plans:
            raise ValidationError(skipped[0]["reason"] if skipped else "Nothing could be updated")
        label = f"Updated {len(plans)} mod{'s' if len(plans) != 1 else ''}" if len(plans) > 1 else f"Updated {wanted[0]['title']}"
        self.content.applier.apply(instance_id, plans, task, history=label)
        task.update(1.0, label + (f" ({len(skipped)} skipped)" if skipped else ""))
        return {"updated": len(plans), "skipped": skipped}
