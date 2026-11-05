"""The Packs page: turning resource packs on and off, their order, the active shader pack, removing with Undo.

The list in options.txt runs from lowest to highest priority, as the game keeps it; the UI shows it the other way up and the
bridge speaks in the UI's order. The game drops a pack it finds incompatible unless that pack is also named in
`incompatibleResourcePacks`, so turning one on writes both lists.
"""
from __future__ import annotations

import logging
import shutil
from pathlib import Path
from typing import Callable

from ..core.audit import AuditLog
from ..core.errors import ValidationError
from ..core.fsutil import read_json, write_json
from ..core.security import safe_join
from ..core.textconfig import get_option, parse_list, read_text, render_list, set_option, write_text
from .content_store import ContentStore
from .horizon_store import ModStore
from .instances import Instances
from .mod_snapshots import Snapshots
from .pack_engines import BACKUPS, Engines
from .pack_formats import PackFormats, uses_file_prefix
from .pack_presets import ShaderPresets
from .pack_scan import HSHADER, RESOURCE_DIR, SHADER_DIR, PackScan
from .trash import Trash

log = logging.getLogger(__name__)
OPTIONS = "options.txt"
SELECTED, FLAGGED = "resourcePacks", "incompatibleResourcePacks"
PREFIX = "file/"
BUILT_IN = "vanilla"
TRASH_PREFIX = "trash-"
SIDECAR = "packs.json"
SCOPE = "packs"


def plain(entry: str) -> str:
    return entry[len(PREFIX):] if entry.startswith(PREFIX) else entry


def compose(selected: list[str], names_low_first: list[str], on_disk: set[str], prefix: str) -> list[str]:
    """The new list: built-ins and entries for packs that are not here stay where they were, ours take the place of the old ones."""
    managed = [i for i, s in enumerate(selected) if plain(s) in on_disk]
    if not managed:
        before, after = selected, []
    else:
        before = [s for s in selected[:managed[0]]]
        after = [s for s in selected[managed[0]:] if plain(s) not in on_disk]
    return [*before, *[f"{prefix}{n}" for n in names_low_first], *after]


class Packs:
    def __init__(self, scan: PackScan, engines: Engines, presets: ShaderPresets, store: ContentStore, snaps: Snapshots, trash: Trash,
                 formats: PackFormats, audit: AuditLog, is_active: Callable[[str], bool], instances: Instances):
        self.scan, self.engines, self.presets, self.store, self.snaps = scan, engines, presets, store, snaps
        self.trash, self.formats, self.audit, self.is_active, self.instances = trash, formats, audit, is_active, instances
        trash.restorers["pack"] = self._restored

    # --- reading ---
    def _options(self, game: Path) -> tuple[str, list[str], list[str]]:
        text = read_text(safe_join(game, OPTIONS))
        return text, parse_list(get_option(text, SELECTED)), parse_list(get_option(text, FLAGGED))

    def view(self, instance_id: str) -> dict:
        instance = self.instances.get(instance_id)
        game = self.scan.game(instance_id)
        _, selected, _ = self._options(game)
        rows = self.scan.resource(instance)
        names = [plain(s) for s in selected]
        for r in rows:
            r["enabled"] = r["file"] in names
            r["rank"] = names.index(r["file"]) if r["enabled"] else -1
        rows.sort(key=lambda r: (0, -r["rank"], "") if r["enabled"] else (1, 0, r["title"].lower()))   # highest priority on top, as the game shows them
        for r in rows:
            del r["rank"]
        engine = self.engines.detect(instance)
        active = self.engines.active(instance, engine["engine"]) if engine["engine"] else ""
        shaders = self.scan.shaders(instance)
        for s in shaders:
            s["active"] = s["file"] == active
        current = self.formats.of(instance["mc_version"])
        return {"type": instance.get("type", ""), "mc_version": instance["mc_version"], "loader": instance.get("loader", ""),
                "format": current[0] if current else None, "resource": rows, "shader": shaders, "engine": engine,
                "active": active, "active_listed": any(s["active"] for s in shaders), "presets": self.presets.list(game),
                "previous": self.presets.can_restore(game), "history": [c for c in self.snaps.list(instance_id) if c.get("scope") == SCOPE][:5]}

    def _idle(self, instance_id: str) -> None:
        if self.is_active(instance_id):
            raise ValidationError("Stop the game first: it rewrites its settings when it closes")

    def _prefix(self, instance: dict) -> str:
        return PREFIX if instance.get("type") == "horizon" or uses_file_prefix(instance["mc_version"]) else ""

    def _on_disk(self, instance: dict) -> list[dict]:
        return self.scan.resource(instance)

    def _write(self, instance: dict, game: Path, text: str, selected: list[str], flagged: list[str]) -> None:
        new = set_option(text, SELECTED, render_list(selected))
        if flagged or get_option(text, FLAGGED) is not None:
            new = set_option(new, FLAGGED, render_list(flagged))
        write_text(safe_join(game, OPTIONS), new, safe_join(game, BACKUPS))

    def _base(self, selected: list[str], prefix: str) -> list[str]:
        """A fresh options.txt has no list yet: start from the game's own default."""
        return selected or ([BUILT_IN] if prefix else [])

    # --- resource packs ---
    def set_enabled(self, instance_id: str, pack_id: str, on: bool) -> bool:
        instance = self.instances.get(instance_id)
        self._idle(instance_id)
        self.scan.path_of(instance_id, pack_id, RESOURCE_DIR)
        rows = self._on_disk(instance)
        row = next((r for r in rows if r["id"] == pack_id), None)
        if row is None:
            raise ValidationError("That is not a resource pack")
        if on and row["problem"]:
            raise ValidationError(row["problem"])
        game = self.scan.game(instance_id)
        text, selected, flagged = self._options(game)
        prefix = self._prefix(instance)
        disk = {r["file"] for r in rows}
        order = [plain(s) for s in selected if plain(s) in disk and plain(s) != row["file"]]
        if on:
            order.append(row["file"])          # new packs go on top
        new = compose(self._base(selected, prefix), order, disk, prefix)
        flagged = [f for f in flagged if plain(f) != row["file"]]
        if on and row["compat"] in ("old", "new"):
            flagged.append(f"{prefix}{row['file']}")
        self._write(instance, game, text, new, flagged)
        return on

    def reorder(self, instance_id: str, ids_top_first: list[str]) -> None:
        """Every turned-on pack, highest priority first. Anything else is refused: the UI's list may be stale."""
        instance = self.instances.get(instance_id)
        self._idle(instance_id)
        game = self.scan.game(instance_id)
        text, selected, flagged = self._options(game)
        rows = self._on_disk(instance)
        disk = {r["file"] for r in rows}
        now = [plain(s) for s in selected if plain(s) in disk]
        wanted = [i.split("/", 1)[1] if isinstance(i, str) and "/" in i else "" for i in ids_top_first]
        if sorted(wanted) != sorted(now):
            raise ValidationError("The list changed. Open it again and retry.")
        self._write(instance, game, text, compose(selected, wanted[::-1], disk, self._prefix(instance)), flagged)

    # --- shader packs ---
    def shader_exists(self, instance: dict, name: str) -> bool:
        return any(s["file"] == name for s in self.scan.shaders(instance))

    def set_active_shader(self, instance_id: str, pack_id: str) -> str:
        """`pack_id` "" turns shaders off."""
        instance = self.instances.get(instance_id)
        self._idle(instance_id)
        engine = self.engines.detect(instance)["engine"]
        name = ""
        if pack_id:
            row = next((s for s in self.scan.shaders(instance) if s["id"] == pack_id), None)
            if row is None:
                raise ValidationError("That is not a shader pack in this instance")
            if row["problem"]:
                raise ValidationError(row["problem"])
            name = row["file"]
        self.engines.set_active(instance, engine, name)
        return name

    def save_preset(self, instance_id: str, name: str) -> dict:
        instance = self.instances.get(instance_id)
        return self.presets.save(instance, self.engines.detect(instance)["engine"], name)

    def apply_preset(self, instance_id: str, preset_id: str) -> dict:
        instance = self.instances.get(instance_id)
        self._idle(instance_id)
        return self.presets.apply(instance, self.engines.detect(instance)["engine"], preset_id, lambda n: self.shader_exists(instance, n))

    def restore_preset(self, instance_id: str) -> dict:
        instance = self.instances.get(instance_id)
        self._idle(instance_id)
        return self.presets.restore(instance, self.engines.detect(instance)["engine"], lambda n: self.shader_exists(instance, n))

    # --- removing ---
    def remove(self, instance_id: str, pack_id: str, horizon_remove=None) -> str:
        """To the trash, out of the lists. Returns the id `undo` takes. `horizon_remove` handles .hshader files, which the Mods tab also lists."""
        instance = self.instances.get(instance_id)
        self._idle(instance_id)
        folder = SHADER_DIR if isinstance(pack_id, str) and pack_id.startswith(SHADER_DIR) else RESOURCE_DIR
        path = self.scan.path_of(instance_id, pack_id, folder)
        game = self.scan.game(instance_id)
        engine = self.engines.detect(instance)["engine"]
        active = folder == SHADER_DIR and bool(engine) and self.engines.active(instance, engine) == path.name
        text, selected, flagged = self._options(game)
        names = [plain(s) for s in selected]
        position = names.index(path.name) if folder == RESOURCE_DIR and path.name in names else -1
        extra = {"path": pack_id, "entry": self.store.read(instance_id).get(pack_id), "position": position, "active": active}
        if horizon_remove is not None and path.suffix.lower() == HSHADER:
            item = horizon_remove(pack_id, extra)
        else:
            item = self.trash.put(kind="pack", source=path, label=path.name, instance_id=instance_id, extra=extra)
            if self.scan.horizon(instance):
                ModStore(game).forget(pack_id, path, "")
        self.store.put(instance_id, {}, [pack_id])
        if position >= 0:
            self._write(instance, game, text, [s for s in selected if plain(s) != path.name], [f for f in flagged if plain(f) != path.name])
        if active:
            self.engines.set_active(instance, engine, "")
        self.audit.record("pack_removed", instance=instance_id, pack=path.name)
        return TRASH_PREFIX + item["id"]

    def _restored(self, meta: dict, target: Path, renamed: bool) -> None:
        """Back from the trash: its source, its place in the list, and whether it was the active shader."""
        extra, instance_id = meta.get("extra") or {}, str(meta.get("instance_id", ""))
        if renamed or not instance_id or not isinstance(extra, dict):
            return
        rel = extra.get("path")
        if isinstance(extra.get("entry"), dict) and isinstance(rel, str):
            self.store.put(instance_id, {rel: extra["entry"]}, [])
        instance = self.instances.get(instance_id)
        position = extra.get("position")
        if isinstance(position, int) and position >= 0:
            game = self.scan.game(instance_id)
            text, selected, flagged = self._options(game)
            entry = f"{self._prefix(instance)}{target.name}"
            if entry not in selected:
                self._write(instance, game, text, [*selected[:position], entry, *selected[position:]], flagged)
        if extra.get("active"):
            self.engines.set_active(instance, self.engines.detect(instance)["engine"], target.name)

    # --- a file changed its name ---
    def rename(self, instance: dict, old: str, new: str, shader: bool) -> None:
        """An update or a version switch brought a new file name: everything that names the pack follows it."""
        game = self.scan.game(instance["id"])
        if shader:
            engine = self.engines.detect(instance)["engine"]
            if engine and self.engines.active(instance, engine) == old:
                self.engines.set_active(instance, engine, new)
            before, after = self.engines.settings_file(game, old), self.engines.settings_file(game, new)
            if before.is_file() and not after.exists():
                shutil.copy2(before, after)
            self.presets.renamed(game, old, new)
            return
        text, selected, flagged = self._options(game)
        swap = lambda items: [s.replace(old, new) if plain(s) == old else s for s in items]   # noqa: E731
        if swap(selected) != selected or swap(flagged) != flagged:
            self._write(instance, game, text, swap(selected), swap(flagged))

    def note_renames(self, change_dir: Path, renames: list[dict]) -> None:
        change_dir.mkdir(parents=True, exist_ok=True)
        write_json(change_dir / SIDECAR, {"renames": renames})

    def undo(self, instance_id: str, change_id: str) -> str:
        instance = self.instances.get(instance_id)
        self._idle(instance_id)
        if change_id.startswith(TRASH_PREFIX):
            return self.trash.restore(change_id[len(TRASH_PREFIX):])["label"]
        if not change_id.replace("-", "").isalnum():
            raise ValidationError("Bad change id")
        side = read_json(self.snaps.root(instance_id) / change_id / SIDECAR)
        label = self.snaps.undo(instance_id, change_id)
        rows = side.get("renames") if isinstance(side, dict) else None
        for r in rows if isinstance(rows, list) else []:
            if isinstance(r, dict) and all(isinstance(r.get(k), str) for k in ("old", "new")):
                self.rename(instance, r["new"], r["old"], bool(r.get("shader")))
                if isinstance(r.get("note"), dict):      # Horizon keeps a file's source in its own note
                    ModStore(self.scan.game(instance_id))._note_source(f"{RESOURCE_DIR}/{r['old']}", r["note"])
        return label
