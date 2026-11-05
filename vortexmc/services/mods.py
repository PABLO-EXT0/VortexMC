"""The mod manager: what is in an instance's mods folder, turning mods on and off, deleting, undoing.

Files stay where they are: turning a mod off renames `x.jar` to `x.jar.disabled`. content.json keeps using the
plain name, so a mod keeps its source and version while it is off.
"""
from __future__ import annotations

import logging
import os
import re
from pathlib import Path
from typing import Callable

from ..core.errors import NotFoundError, ValidationError
from ..core.fsutil import inside
from .content_store import DISABLED, ContentStore
from .content_types import LOADER_PREF
from .instances import Instances
from .mod_snapshots import Snapshots
from .modmeta import pick, read_mod
from .trash import Trash

log = logging.getLogger(__name__)
MAX_FILES = 3000
TRASH_PREFIX = "trash-"
PATH = re.compile(r"^mods/[^/\\:]{1,190}\.jar\Z")


class Mods:
    def __init__(self, instances: Instances, store: ContentStore, snaps: Snapshots, is_active: Callable[[str], bool],
                 trash: Trash):
        self.instances, self.store, self.snaps, self.is_active, self.trash = instances, store, snaps, is_active, trash
        trash.restorers["mod"] = self._restored
        self.problems: Callable[[str], dict[str, list[dict]]] | None = None   # set by GameServices: health findings per mod
        self.provenance = None   # set by GameServices: Provenance, for "hash verified" / "modified since install" marks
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
        found: dict[str, list[dict]] = {}
        if self.problems is not None:
            try:
                found = self.problems(instance_id)
            except Exception:   # the list must open even if the checker cannot run
                log.exception("Health check failed while listing mods")
        marks: dict[str, dict] = {}
        if self.provenance is not None:
            try:
                marks = self.provenance.states(instance_id, [m["path"] for m in mods])
            except Exception:   # marks are a convenience: the list must open without them
                log.exception("Could not read where the mods came from")
        rows = [{"path": m["path"], "file": m["file"], "enabled": m["enabled"], "size": m["size"], "title": m["title"],
                 "version": m["version"], "mod_id": m["mod_id"], "loaders": sorted(m["variants"]),
                 "source": m["source"] or "manual", "project_id": m["project_id"], "version_id": m["version_id"],
                 "role": m["role"], "tracked": m["tracked"], "damaged": bool(m["error"]),
                 "prov": marks.get(m["path"]),
                 "problems": found.get(m["path"], []), "level": found[m["path"]][0]["severity"] if found.get(m["path"]) else ""}
                for m in mods]
        return {"mods": rows, "history": [c for c in self.snaps.list(instance_id) if not c["scope"]][:10],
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
        """Move a mod to the trash (nothing is deleted for good). Returns the change id that `undo` accepts."""
        self._instance(instance_id)
        self._idle(instance_id)
        plain, off = self._file(instance_id, path)
        entry = self.store.read(instance_id).get(path)
        ids = []
        for f in (plain, off):
            if f.is_file():
                item = self.trash.put(kind="mod", source=f, label=f.name, instance_id=instance_id,
                                      extra={"path": path, "entry": entry})
                ids.append(item["id"])
        self.store.put(instance_id, {}, [path])
        return TRASH_PREFIX + ids[0]

    def _restored(self, meta: dict, _target: Path, renamed: bool) -> None:
        """A mod came back from the trash: give it its source and version again (not when it came back under a new name)."""
        extra = meta.get("extra") or {}
        if not renamed and isinstance(extra.get("entry"), dict) and isinstance(extra.get("path"), str):
            self.store.put(str(meta.get("instance_id", "")), {extra["path"]: extra["entry"]}, [])

    def undo(self, instance_id: str, change_id: str) -> str:
        self._instance(instance_id)
        self._idle(instance_id)
        if change_id.startswith(TRASH_PREFIX):   # a delete: the file is in the trash
            return self.trash.restore(change_id[len(TRASH_PREFIX):])["label"]
        return self.snaps.undo(instance_id, change_id)
