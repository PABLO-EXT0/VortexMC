"""Discover + install: one search over Modrinth and CurseForge, versions, install plans, and installs.

Installs download into a staging folder first and only move into the instance when every file arrived and
verified, so a failed dependency never leaves a half-installed mod behind.
"""
from __future__ import annotations

import logging
import os
import shutil
import uuid
from concurrent.futures import ThreadPoolExecutor
from itertools import zip_longest
from pathlib import Path
from typing import Any, Callable

from ..core.errors import NotConfiguredError, ValidationError, VortexError
from ..core.fsutil import inside
from ..core.paths import Paths
from ..core.tasks import Task
from .apicache import ApiCache
from .content_plan import Planner
from .content_store import ContentStore
from .content_types import (SORTS, SOURCES, TARGET_DIR, check_kind, check_ref, download_host_ok, hit_compatible,
                            loaders_for, version_compatible)
from .curseforge import CurseForge
from .downloader import Downloader, Item
from .instances import Instances
from .modrinth import Modrinth

log = logging.getLogger(__name__)

PAGE_SIZE = 20
LOADER_LABEL = {"fabric": "Fabric", "quilt": "Quilt", "forge": "Forge", "neoforge": "NeoForge"}
KIND_LABEL = {"mod": "mods", "modpack": "modpack", "resourcepack": "resource packs", "shader": "shaders", "datapack": "data packs"}


class Content:
    def __init__(self, paths: Paths, downloader: Downloader, instances: Instances, is_active: Callable[[str], bool],
                 cf_key: Callable[[], str | None], *, modrinth: Modrinth | None = None,
                 curseforge: CurseForge | None = None, host_ok: Callable[[Any], bool] = download_host_ok):
        cache = ApiCache(paths.db_file)
        self.paths, self.dl, self.instances, self.is_active = paths, downloader, instances, is_active
        self._cf_key, self._host_ok = cf_key, host_ok

        def key() -> str:
            value = cf_key()
            if not value:
                raise NotConfiguredError("CurseForge is not configured. Set VORTEX_CF_API_KEY (see the README).",
                                         details={"secret": "curseforge_api_key"})
            return value

        self.clients: dict[str, Any] = {"modrinth": modrinth or Modrinth(cache),
                                        "curseforge": curseforge or CurseForge(cache, key)}
        self.store = ContentStore(instances)
        self.planner = Planner(self.clients, self.store)

    # --- search ---
    def _available(self, wanted: list[str]) -> tuple[list[str], list[dict]]:
        use, notes = [], []
        for s in SOURCES:
            if s not in wanted:
                continue
            if s == "curseforge" and not self._cf_key():
                notes.append({"source": s, "code": "not_configured",
                              "message": "CurseForge is not configured, so only Modrinth results are shown."})
                continue
            use.append(s)
        return use, notes

    def search(self, *, query: str, kind: str, sources: list[str], mc: str, loader: str, category: str, sort: str,
               page: int, show_incompatible: bool) -> dict:
        check_kind(kind)
        if sort not in SORTS:
            raise ValidationError(f"Unknown sort order: {sort}")
        use, errors = self._available(sources or list(SOURCES))
        if not use:
            return {"hits": [], "page": page, "has_more": False, "total": 0, "errors": errors, "stale": False}
        loaders = loaders_for(kind, loader)
        strict = not show_incompatible
        limit = PAGE_SIZE // len(use)
        cats = self._category_ids(kind, category, use, errors) if category else {}
        results: dict[str, tuple[list[dict], int, bool]] = {}

        def one(source: str):
            try:
                if category and source not in cats:
                    return source, None
                return source, self.clients[source].search(
                    query=query, kind=kind, mc=mc if strict else "", loaders=loaders if strict else [],
                    category=cats.get(source, ""), sort=sort, offset=page * limit, limit=limit)
            except VortexError as e:
                return source, e

        with ThreadPoolExecutor(max_workers=len(use)) as pool:
            for source, outcome in pool.map(one, use):
                if isinstance(outcome, VortexError):
                    errors.append({"source": source, "code": outcome.code, "message": outcome.message})
                elif outcome is not None:
                    results[source] = outcome
        hits, seen = [], {}
        for row in zip_longest(*[results[s][0] for s in use if s in results]):
            for h in row:
                if h is None:
                    continue
                key = (h["kind"], h["slug"].lower())
                if key in seen:
                    seen[key].setdefault("also", []).append(h["source"])
                    continue
                h["compatible"] = True if strict and (mc or loaders) else hit_compatible(h, mc, loaders)
                seen[key] = h
                hits.append(h)
        total = sum(r[1] for r in results.values())
        return {"hits": hits, "page": page, "total": total, "errors": errors,
                "has_more": any((page + 1) * limit < r[1] for r in results.values()),
                "stale": any(r[2] for r in results.values())}

    def _category_ids(self, kind: str, slug: str, use: list[str], errors: list[dict]) -> dict[str, str]:
        out = {}
        for source in use:
            try:
                match = next((c for c in self.clients[source].categories(kind) if c["slug"] == slug), None)
            except VortexError:
                match = None
            if match:
                out[source] = match.get("id") or slug
            else:
                errors.append({"source": source, "code": "skipped", "message": f"{source.title()} has no category “{slug}”."})
        return out

    def categories(self, kind: str) -> list[dict]:
        check_kind(kind)
        merged: dict[str, dict] = {}
        for source in self._available(list(SOURCES))[0]:
            try:
                for c in self.clients[source].categories(kind):
                    merged.setdefault(c["slug"], {"slug": c["slug"], "name": c["name"], "sources": []})["sources"].append(source)
            except VortexError as e:
                log.info("Categories from %s unavailable: %s", source, e.message)
        return sorted(merged.values(), key=lambda c: c["name"].lower())

    def versions(self, source: str, project_id: str, kind: str, mc: str, loader: str, all_versions: bool) -> list[dict]:
        client = self._client(source)
        loaders = loaders_for(kind, loader)
        found = client.versions(check_ref(project_id, "project id"), "" if all_versions else mc, [] if all_versions else loaders)
        for v in found:
            v["compatible"] = version_compatible(v, mc, loaders)
        found.sort(key=lambda v: v.get("date") or "", reverse=True)
        return found

    def _client(self, source: str):
        if source not in self.clients:
            raise ValidationError(f"Unknown source: {source}")
        return self.clients[source]

    # --- installs ---
    def _target(self, instance_id: str, kind: str, world: str) -> tuple[dict, str]:
        instance = self.instances.get(instance_id)
        if instance.get("type") == "horizon":
            raise ValidationError("Horizon instances do not use Modrinth or CurseForge content: Horizon has no "
                                  "Fabric, Quilt, Forge or NeoForge mods.")
        if kind == "modpack":
            raise ValidationError("Installing modpacks is not available yet. Open it on the website for now.")
        if kind == "mod" and not instance.get("loader"):
            raise ValidationError("Add a mod loader (Fabric, Quilt, Forge or NeoForge) to this instance first, then install mods.")
        if kind == "datapack":
            if world not in self.store.worlds(instance_id):
                raise ValidationError("Pick the world this data pack is for. Worlds appear after you create one in the game.")
            return instance, f"saves/{world}/datapacks"
        return instance, TARGET_DIR[kind]

    def plan(self, instance_id: str, source: str, project_id: str, kind: str, version_id: str = "", world: str = "") -> dict:
        check_kind(kind)
        instance, folder = self._target(instance_id, kind, world)
        self._client(source)
        return self.planner.plan(instance=instance, source=source, project_id=check_ref(project_id, "project id"),
                                 version_id=check_ref(version_id, "version id") if version_id else "", kind=kind,
                                 folder=folder, download_ok=self._host_ok)

    def install(self, instance_id: str, source: str, project_id: str, kind: str, version_id: str, world: str,
                force: bool, task: Task) -> dict:
        if self.is_active(instance_id):
            raise ValidationError("Stop the game first")
        task.update(0.02, "Checking what to install")
        plan = self.plan(instance_id, source, project_id, kind, version_id, world)
        blocking = [p for p in plan["problems"] if p["level"] == "blocking"]
        if blocking:
            raise ValidationError(blocking[0]["message"], details={"problems": plan["problems"]})
        if any(p["level"] == "warning" for p in plan["problems"]) and not force:
            raise ValidationError("This install needs your confirmation first.", details={"problems": plan["problems"]})
        todo = [i for i in plan["items"] if i["action"] != "skip"]
        if not todo:
            task.update(1.0, "Already installed")
            return plan
        for i in todo:
            if not self._host_ok(i["file"]["url"]):
                raise ValidationError(f"Refusing to download {i['file']['name']}: the link is not on a trusted download host.")
        game = self.instances.game_dir(instance_id)
        instance = self.instances.get(instance_id)
        stage = self.paths.tmp_dir / f"content-{uuid.uuid4().hex[:10]}"
        try:
            staged = [(i, stage / f"{n}-{Path(i['path']).name}") for n, i in enumerate(todo)]
            self.dl.run([Item(i["file"]["url"], dest, i["file"].get("size"), i["file"].get("sha1")) for i, dest in staged],
                        task, label=f"Downloading {KIND_LABEL[kind]}", span=(0.05, 0.95), thorough=True)
            task.check_cancelled()
            added, removed = {}, []
            for i, src in staged:
                final = inside(game, i["path"])
                final.parent.mkdir(parents=True, exist_ok=True)
                _move(src, final)
                added[i["path"]] = {"source": source, "project_id": i["project_id"], "version_id": i["version_id"],
                                    "title": i["title"], "kind": kind, "version": i["version"], "role": i["role"],
                                    "sha1": i["file"].get("sha1"), "size": i["file"].get("size"),
                                    "loader": instance_loader(instance, kind), "mc_version": instance["mc_version"]}
                if i["replaces"]:
                    inside(game, i["replaces"]).unlink(missing_ok=True)
                    removed.append(i["replaces"])
            self.store.record(instance_id, added, removed)
        finally:
            shutil.rmtree(stage, ignore_errors=True)
        task.update(1.0, f"Installed {len(todo)} file{'s' if len(todo) != 1 else ''}")
        return plan


def instance_loader(instance: dict, kind: str) -> str:
    return instance.get("loader", "") if kind == "mod" else ""


def _move(src: Path, dst: Path) -> None:
    try:
        os.replace(src, dst)
    except OSError:  # another drive: copy, then drop the staged file
        shutil.copy2(src, dst)
        src.unlink(missing_ok=True)
