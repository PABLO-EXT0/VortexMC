"""Fast mode: a short, fixed list of well-known Fabric performance mods, resolved against Modrinth at install time.

Only mods that have a build for the instance's Minecraft version are offered, so a new Minecraft release never
produces a broken list. The UI sends slugs only; the list below is the allowlist and the download itself goes
through the normal planner, host check and hash verification.
"""
from __future__ import annotations

import logging
from concurrent.futures import ThreadPoolExecutor
from typing import Any

from ..core.errors import NetworkError, NotFoundError, ValidationError, VortexError
from ..core.tasks import Task
from .content import Content
from .content_types import pick_best
from .instances import Instances

log = logging.getLogger(__name__)

LOADERS = ["fabric"]
# slug (a Modrinth project slug, checked against modrinth.com in Nov 2026), name, what it does, tier
CURATED: tuple[tuple[str, str, str, str], ...] = (
    ("sodium", "Sodium", "Faster, smoother rendering", "core"),
    ("lithium", "Lithium", "Faster game logic, same behavior", "core"),
    ("ferrite-core", "FerriteCore", "Uses less memory", "core"),
    ("modernfix", "ModernFix", "Quicker startup, less memory", "core"),
    ("immediatelyfast", "ImmediatelyFast", "Faster text and menu drawing", "extra"),
    ("entityculling", "Entity Culling", "Skips drawing what you cannot see", "extra"),
)
SLUGS = tuple(c[0] for c in CURATED)


def check_slugs(value: Any) -> list[str] | None:
    """None = everything available. Anything outside the list is refused."""
    if value is None:
        return None
    if not isinstance(value, list) or len(value) > len(SLUGS) or not all(isinstance(s, str) and s in SLUGS for s in value):
        raise ValidationError("Unknown performance mod")
    return list(dict.fromkeys(value))


class FastMode:
    def __init__(self, content: Content, instances: Instances, is_active):
        self.content, self.instances, self.is_active = content, instances, is_active

    def catalog(self, mc: str, instance_id: str = "") -> list[dict]:
        """Every curated mod with `available` for this Minecraft version (and `installed` for an instance)."""
        client = self.content.clients["modrinth"]

        def one(row: tuple[str, str, str, str]) -> dict:
            slug, title, does, tier = row
            out = {"slug": slug, "title": title, "does": does, "tier": tier, "available": False, "version": "",
                   "installed": False, "reason": ""}
            try:
                best = pick_best(client.versions(slug, mc, LOADERS), mc, LOADERS)
            except NotFoundError:
                out["reason"] = "Not found on Modrinth."
                return out
            except VortexError as e:
                out["error"], out["reason"] = e.code, e.message
                return out
            if best is None or not best["downloadable"]:
                out["reason"] = f"No Fabric build for Minecraft {mc} yet."
                return out
            out.update(available=True, version=best["number"] or best["name"])
            if instance_id and self.content.store.find(instance_id, "modrinth", best["project_id"]):
                out["installed"] = True
            return out

        with ThreadPoolExecutor(max_workers=len(CURATED)) as pool:
            rows = list(pool.map(one, CURATED))
        if all(r.get("error") for r in rows):   # nothing answered: say so instead of "nothing is available"
            raise NetworkError("Could not reach Modrinth to look up the performance mods. Check the connection and try again.")
        return rows

    def install(self, instance_id: str, slugs: list[str] | None, task: Task) -> dict:
        inst = self.instances.get(instance_id)
        if inst.get("type") == "horizon" or inst.get("loader") != "fabric":
            raise ValidationError("Performance mods are for Fabric instances. Switch this instance to Fabric first.")
        if self.is_active(instance_id):
            raise ValidationError("Stop the game first")
        task.update(0.02, "Looking up builds")
        rows = {r["slug"]: r for r in self.catalog(inst["mc_version"], instance_id)}
        wanted = [s for s in (slugs if slugs is not None else SLUGS)]
        plans, skipped, titles = [], [], {}
        for slug in wanted:
            row = rows[slug]
            if row["installed"]:
                continue
            if not row["available"]:
                skipped.append({"slug": slug, "title": row["title"], "reason": row["reason"] or "Not available"})
                continue
            try:
                plan = self.content.plan(instance_id, "modrinth", slug, "mod")
            except VortexError as e:
                skipped.append({"slug": slug, "title": row["title"], "reason": e.message})
                continue
            bad = next((p for p in plan["problems"] if p["level"] in ("blocking", "warning")), None)
            if bad:   # a conflict or an existing file: leave the decision to the Discover page, never force here
                skipped.append({"slug": slug, "title": row["title"], "reason": bad["message"]})
                continue
            plans.append(plan)
            titles[slug] = row["title"]
        count = self.content.applier.apply(instance_id, plans, task) if plans else 0
        added = [titles[s] for s in titles]
        msg = f"Added {len(added)} performance mod{'s' if len(added) != 1 else ''}" if added else "Nothing new to add"
        task.update(1.0, msg + (f", {len(skipped)} skipped" if skipped else ""))
        task.result = {"added": added, "skipped": skipped}
        log.info("Fast mode on %s: %d files, %d skipped", instance_id, count, len(skipped))
        return {"added": added, "skipped": skipped, "files": count}
