"""What a modpack installed into an instance, and what an update would change.

The record lives at `<game dir>/.vortex/modpack.json` (inside the game folder so one Undo restores it with the
mods): the pack's source, version, and the checksum of every file and override it wrote. An update compares
that record with the new pack so it never overwrites what the player changed, never brings back what they
removed, and only deletes files that are still exactly as the pack left them.
"""
from __future__ import annotations

import time
from pathlib import Path

from ..core.fsutil import inside, read_json, write_json
from ..core.security import hash_file
from .content_store import DISABLED, on_disk

RECORD = ".vortex/modpack.json"
SOURCES = ("modrinth", "curseforge")   # packs that can be updated by themselves; anything else came from a file


def read_record(game: Path) -> dict | None:
    data = read_json(game / RECORD)
    return data if isinstance(data, dict) and isinstance(data.get("files"), dict) else None


def write_record(game: Path, *, pack: dict, origin: dict, items: list[dict], overrides: list[dict], chosen: set[str],
                 loader_version: str) -> None:
    write_json(game / RECORD, {
        "version": 1, "format": pack["format"], "name": pack["name"], "pack_version": pack["version"], "installed": time.time(),
        "source": origin.get("source", "file"), "project_id": origin.get("project_id", ""), "version_id": origin.get("version_id", ""),
        "mc_version": pack["mc_version"], "loader": pack["loader"], "loader_version": loader_version,
        "files": {i["path"]: {"sha1": i["file"]["sha1"], "source": i["source"], "project_id": i["project_id"],
                              "optional": i["path"] in chosen and bool(i.get("optional"))} for i in items},
        "overrides": {o["path"]: o["sha1"] for o in overrides}})


def view(record: dict | None) -> dict | None:
    """What the UI may show about an installed pack."""
    if not record:
        return None
    return {"name": str(record.get("name", "")), "version": str(record.get("pack_version", "")), "format": record.get("format", ""),
            "source": record.get("source", "file"), "project_id": record.get("project_id", ""), "version_id": record.get("version_id", ""),
            "installed": record.get("installed"), "files": len(record.get("files", {})),
            "can_update": record.get("source") in SOURCES and bool(record.get("project_id"))}


def _sha1_on_disk(game: Path, path: str) -> str | None:
    plain = inside(game, path)
    for f in (plain, plain.with_name(plain.name + DISABLED)):
        if f.is_file():
            return hash_file(f)
    return None


def plan_update(old: dict, items: list[dict], overrides: list[dict], game: Path) -> dict:
    """Decide, file by file, what an update to `items`/`overrides` does. Nothing is touched.

    Returns {items: every pack item the instance should now have, install: [items with action/replaces], remove: [paths],
    write: [overrides to write], removed_by_player, kept_changed, kept_overrides}.
    """
    old_files = old.get("files", {})
    new_paths = {i["path"] for i in items}
    chosen_keys = {(e.get("source"), e.get("project_id")) for e in old_files.values() if e.get("optional") and e.get("project_id")}
    chosen_paths = {p for p, e in old_files.items() if e.get("optional")}
    install, included, claimed, removed_by_player = [], [], set(), 0
    for i in items:
        key = (i["source"], i["project_id"]) if i["project_id"] else None
        if i.get("optional") and i["path"] not in chosen_paths and key not in chosen_keys:
            continue   # an optional file the player did not pick the first time
        included.append(i)
        prev, replaces = old_files.get(i["path"]), None
        if prev is None and key:  # same project under a new file name (version in the name): replace the old file
            gone = next((p for p, e in old_files.items() if p not in new_paths and p not in claimed
                         and (e.get("source"), e.get("project_id")) == key), None)
            if gone:
                replaces, prev = gone, old_files[gone]
                claimed.add(gone)
        if prev is not None:
            if on_disk(game, replaces or i["path"]) is None:
                removed_by_player += 1   # the player took it out: an update does not put it back
                continue
            if replaces is None and prev.get("sha1") == i["file"]["sha1"]:
                continue   # same build as before
        install.append({**i, "action": "replace" if prev is not None else "install", "replaces": replaces})
    remove, kept_changed = [], 0
    for path, e in old_files.items():
        if path in new_paths or path in claimed or on_disk(game, path) is None:
            continue
        if _sha1_on_disk(game, path) == e.get("sha1"):
            remove.append(path)
        else:
            kept_changed += 1   # edited or swapped by hand: leave it
    old_ov, write, kept_overrides = old.get("overrides", {}), [], 0
    for o in overrides:
        target = inside(game, o["path"])
        if target.is_file():
            disk = hash_file(target)
            if disk == o["sha1"]:
                continue
            if old_ov.get(o["path"]) != disk:
                kept_overrides += 1   # the player changed this file (or it was theirs): keep it
                continue
        elif old_ov.get(o["path"]) == o["sha1"]:
            continue   # unchanged in the pack and removed by the player
        write.append(o)
    return {"items": included, "install": install, "remove": remove, "write": write, "removed_by_player": removed_by_player,
            "kept_changed": kept_changed, "kept_overrides": kept_overrides}
