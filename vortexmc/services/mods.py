"""The mod manager: what is in an instance's mods folder, turning mods on and off, deleting, undoing.

Files stay where they are: turning a mod off renames `x.jar` to `x.jar.disabled`. content.json keeps using the
plain name, so a mod keeps its source and version while it is off.
"""
from __future__ import annotations

import os
import re
from pathlib import Path
from typing import Callable

from ..core.errors import NotFoundError, ValidationError
from ..core.fsutil import inside
from .content_store import DISABLED, ContentStore
from .content_types import LOADER_PREF
from .instances import Instances
from .mod_checks import analyze
from .mod_snapshots import Snapshots
from .modmeta import pick, read_mod

MAX_FILES = 3000
RANK = {"error": 0, "warning": 1, "tip": 2}
OWNER_ONLY = ("dependency_off", "missing_dependency", "conflict")
PATH = re.compile(r"^mods/[^/\\:]{1,190}\.jar$")


class Mods:
    def __init__(self, instances: Instances, store: ContentStore, snaps: Snapshots, is_active: Callable[[str], bool]):
        self.instances, self.store, self.snaps, self.is_active = instances, store, snaps, is_active
        self._meta: dict[tuple, dict] = {}  # (path, size, mtime) -> read_mod result, so a re-open is instant

    # --- reading ---
    def _read(self, f: Path) -> dict:
        st = f.stat()
        key = (str(f), st.st_size, st.st_mtime_ns)
        if key not in self._meta:
            if len(self._meta) > 4000:
                self._meta.clear()
            self._meta[key] = read_mod(f)
        return self._meta[key]

    def scan(self, instance_id: str, loader: str = "") -> list[dict]:
        accepted = LOADER_PREF.get(loader, [])
        game, tracked = self.instances.game_dir(instance_id), self.store.read(instance_id)
        folder, found = game / "mods", {}
        for f in sorted(folder.iterdir(), key=lambda p: p.name.lower()) if folder.is_dir() else []:
            name = f.name
            off = name.lower().endswith(".jar" + DISABLED)
            plain = name[: -len(DISABLED)] if off else name
            if not f.is_file() or not plain.lower().endswith(".jar") or len(found) >= MAX_FILES:
                continue
            if off and plain in found:  # both exist: the turned-on one wins
                continue
            st = f.stat()
            meta = self._read(f)
            path = f"mods/{plain}"
            entry = tracked.get(path, {})
            info = pick(meta["variants"], accepted) or {}
            found[plain] = {"path": path, "file": name, "title": info.get("name") or entry.get("title") or Path(plain).stem,
                            "version": info.get("version", ""), "mod_id": info.get("id", ""), "enabled": not off, "size": st.st_size, "mtime": st.st_mtime,
                            "variants": meta["variants"], "error": meta["error"], "tracked": bool(entry),
                            "source": entry.get("source", ""), "project_id": entry.get("project_id", ""),
                            "version_id": entry.get("version_id", ""), "role": entry.get("role", ""),
                            "installed": entry.get("installed")}
        return list(found.values())

    def list(self, instance_id: str) -> dict:
        instance = self._instance(instance_id)
        mods = self.scan(instance_id, instance.get("loader", ""))
        issues = analyze(mods, instance.get("loader", ""))
        level: dict[str, str] = {}
        for f in issues:  # a missing dependency or conflict marks the mod that has it, not the one named
            for p in f["paths"][:1] if f["code"] in OWNER_ONLY else f["paths"]:
                if p not in level or RANK[f["level"]] < RANK[level[p]]:
                    level[p] = f["level"]
        rows = [{"path": m["path"], "file": m["file"], "enabled": m["enabled"], "size": m["size"], "title": m["title"],
                 "version": m["version"], "mod_id": m["mod_id"], "loaders": sorted(m["variants"]),
                 "source": m["source"] or "manual", "project_id": m["project_id"], "version_id": m["version_id"],
                 "role": m["role"], "tracked": m["tracked"], "damaged": bool(m["error"]), "level": level.get(m["path"], "")}
                for m in mods]
        return {"mods": rows, "issues": issues, "history": self.snaps.list(instance_id)[:10],
                "loader": instance.get("loader", ""), "mc_version": instance["mc_version"]}

    # --- changes ---
    def _instance(self, instance_id: str) -> dict:
        instance = self.instances.get(instance_id)
        if instance.get("type") == "horizon":
            raise ValidationError("Horizon instances do not use Fabric, Quilt, Forge or NeoForge mods.")
        return instance

    def _idle(self, instance_id: str) -> None:
        if self.is_active(instance_id):
            raise ValidationError("Stop the game first")

    def _file(self, instance_id: str, path: str) -> tuple[Path, Path]:
        """(turned-on name, turned-off name) of a mod that exists in the mods folder."""
        if not isinstance(path, str) or not PATH.match(path) or ".." in path:
            raise ValidationError("Bad mod path")
        plain = inside(self.instances.game_dir(instance_id), path)
        off = plain.with_name(plain.name + DISABLED)
        if not plain.is_file() and not off.is_file():
            raise NotFoundError("That mod is no longer in the mods folder")
        return plain, off

    def toggle(self, instance_id: str, path: str, enabled: bool) -> bool:
        self._instance(instance_id)
        self._idle(instance_id)
        plain, off = self._file(instance_id, path)
        src, dst = (off, plain) if enabled else (plain, off)
        if not src.is_file():
            return enabled  # already in that state
        if dst.exists():
            raise ValidationError(f"{dst.name} already exists. Remove one of the two files first.")
        os.replace(src, dst)
        return enabled

    def delete(self, instance_id: str, path: str) -> str:
        """Remove a mod. Returns the id of the change that undoes it."""
        self._instance(instance_id)
        self._idle(instance_id)
        plain, off = self._file(instance_id, path)
        change = self.snaps.begin(instance_id, f"Removed {plain.name}")
        try:
            change.save(path)
            for f in (plain, off):
                f.unlink(missing_ok=True)
            self.store.put(instance_id, {}, [path])
            change.commit([])
        except BaseException:
            change.discard()
            raise
        return change.id

    def undo(self, instance_id: str, change_id: str) -> str:
        self._instance(instance_id)
        self._idle(instance_id)
        return self.snaps.undo(instance_id, change_id)
