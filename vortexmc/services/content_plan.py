"""Install planning: pick a version, follow required dependencies, say what will happen and what could go wrong.

A plan is pure data. Nothing is written until `Content.install` runs it, and it re-plans from ids on the
backend, so the UI never supplies a URL to download.
"""
from __future__ import annotations

from typing import Any, Callable

from ..core.errors import NotFoundError, ValidationError
from ..core.fsutil import inside
from .content_store import ContentStore
from .content_types import loaders_for, pick_best, safe_filename, version_compatible

MAX_DEPTH = 8
MAX_ITEMS = 40


def problem(level: str, code: str, message: str, project_id: str = "") -> dict:
    return {"level": level, "code": code, "message": message, "project_id": project_id}


def describe_target(mc: str, loaders: list[str]) -> str:
    names = {"fabric": "Fabric", "quilt": "Quilt", "forge": "Forge", "neoforge": "NeoForge"}
    return f"Minecraft {mc}" + (f" on {names.get(loaders[0], loaders[0])}" if loaders else "")


class Planner:
    """`sources` maps a source name to a client with versions(), version() and titles()."""

    def __init__(self, sources: dict[str, Any], store: ContentStore):
        self.sources, self.store = sources, store

    def plan(self, *, instance: dict, source: str, project_id: str, version_id: str, kind: str, folder: str,
             download_ok: Callable[[str], bool]) -> dict:
        mc, loaders = instance["mc_version"], loaders_for(kind, instance.get("loader", ""))
        client = self.sources[source]
        target = describe_target(mc, loaders)
        items: list[dict] = []
        problems: list[dict] = []
        seen: set[str] = set()
        installed_ids = {e.get("project_id") for e in self.store.read(instance["id"]).values() if e.get("source") == source}
        queue: list[tuple[str, str, str, int]] = [(project_id, version_id, "main", 0)]

        while queue:
            pid, vid, role, depth = queue.pop(0)
            if pid in seen:
                continue
            seen.add(pid)
            if len(items) >= MAX_ITEMS:
                problems.append(problem("blocking", "too_many", "This needs too many other projects to install automatically."))
                break
            ver = self._choose(client, pid, vid, role, mc, loaders, target, problems)
            if ver is None:
                continue
            pid = ver["project_id"] or pid
            item = self._item(instance, source, ver, role, folder, problems, download_ok)
            if item is None:
                continue
            items.append(item)
            if depth >= MAX_DEPTH:
                continue
            for dep in ver["deps"]:
                dep_pid = dep.get("project_id")
                if dep["type"] == "incompatible" and dep_pid in installed_ids:
                    problems.append(problem("warning", "conflict", f"{item['title'] or ver['name']} does not work with "
                                            f"a project you already have installed (id {dep_pid}).", dep_pid))
                if dep["type"] != "required":
                    continue
                if not dep_pid and dep.get("version_id"):
                    try:
                        dep_pid = client.version("", dep["version_id"])["project_id"]
                    except (NotFoundError, ValidationError):
                        dep_pid = None
                if dep_pid and dep_pid not in seen:
                    queue.append((dep_pid, dep.get("version_id") or "", "dependency", depth + 1))

        self._titles(client, items)
        self._check_files(instance, items, problems)
        ok = not any(p["level"] == "blocking" for p in problems)
        return {"instance_id": instance["id"], "kind": kind, "source": source, "items": items, "problems": problems,
                "ok": ok, "bytes": sum(int((i["file"] or {}).get("size") or 0) for i in items if i["action"] != "skip")}

    def _choose(self, client: Any, pid: str, vid: str, role: str, mc: str, loaders: list[str], target: str,
                problems: list[dict]) -> dict | None:
        level = "blocking" if role == "main" else "warning"
        try:
            if vid:
                ver = client.version(pid, vid)
                if ver["project_id"] and ver["project_id"] != pid:
                    raise ValidationError("That version belongs to another project")
                if not version_compatible(ver, mc, loaders):
                    if role == "main":
                        problems.append(problem("warning", "incompatible_version",
                                                f"{ver['name']} is not listed for {target}. It may not load.", pid))
                    else:  # a pinned dependency that does not fit: look for one that does
                        ver = None
            else:
                ver = None
            if ver is None:
                ver = pick_best(client.versions(pid, mc, loaders), mc, loaders)
        except NotFoundError:
            ver = None
        if ver is None:
            what = "This project has" if role == "main" else f"A required project (id {pid}) has"
            problems.append(problem(level, "no_version", f"{what} no build for {target}.", pid))
            return None
        if not ver["downloadable"]:
            what = "can only be downloaded from its CurseForge page" if ver["source"] == "curseforge" else "has no downloadable file"
            problems.append(problem(level, "manual_download", f"{ver['name']} {what}.", pid))
            return None
        return ver

    def _item(self, instance: dict, source: str, ver: dict, role: str, folder: str, problems: list[dict],
              download_ok: Callable[[str], bool]) -> dict | None:
        file = ver["file"]
        level = "blocking" if role == "main" else "warning"
        try:
            name = safe_filename(file["name"])
            if not download_ok(file["url"]):
                raise ValidationError(f"{name} is hosted outside the trusted download sites, so it was not offered.")
        except ValidationError as e:
            problems.append(problem(level, "bad_file", e.message, ver["project_id"]))
            return None
        path = f"{folder}/{name}"
        have = self.store.find(instance["id"], source, ver["project_id"])
        action, replaces = "install", None
        if have and (role == "dependency" or have[1].get("version_id") == ver["id"]):
            action = "skip"  # a dependency you already have is left alone
        elif have:
            action, replaces = "replace", (have[0] if have[0] != path else None)
        return {"role": role, "source": source, "project_id": ver["project_id"], "title": "", "version_id": ver["id"],
                "version": ver["number"] or ver["name"], "channel": ver["channel"], "file": file, "path": path,
                "action": action, "replaces": replaces, "name": ver["name"]}

    def _titles(self, client: Any, items: list[dict]) -> None:
        try:
            found = client.titles([i["project_id"] for i in items])
        except Exception:  # a missing title must never block an install
            found = {}
        for i in items:
            i["title"] = found.get(i["project_id"]) or i["name"] or i["project_id"]

    def _check_files(self, instance: dict, items: list[dict], problems: list[dict]) -> None:
        game_dir = self.store.instances.game_dir(instance["id"])
        tracked = set(self.store.read(instance["id"]))
        for i in items:
            if i["action"] == "install" and i["path"] not in tracked and inside(game_dir, i["path"]).exists():
                problems.append(problem("warning", "overwrite", f"{i['path']} already exists and will be replaced.", i["project_id"]))
