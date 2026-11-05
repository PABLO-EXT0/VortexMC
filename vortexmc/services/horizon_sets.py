"""Mod sets: named lists of which mods are on, per instance, in `.vortex/horizon-sets.json`.

A set holds mod ids, not files, so an updated mod stays in its sets. Switching only rewrites `mod.<id>` lines in
`horizon-mods.txt`, and never compiles: a native build already made for that exact list of files is picked up again by its
cache key, anything else waits for the player to prepare it behind the trust gate. "Vanilla Horizon" is built in and empty.
"""
from __future__ import annotations

import re
import secrets
from typing import Callable

from ..core.errors import NotFoundError, ValidationError
from ..core.fsutil import read_json, write_json
from .horizon_bundle import ID
from .horizon_store import ModStore, read_enabled, set_many

FILE = ".vortex/horizon-sets.json"
VANILLA = "vanilla"
MAX_SETS = 32
MAX_NAME = 48
SET_ID = re.compile(r"^[a-f0-9]{8}\Z")


class Sets:
    def __init__(self, native, is_active: Callable[[str], bool], audit):
        self.native, self.is_active, self.audit = native, is_active, audit

    def _read(self, store: ModStore) -> dict:
        data = read_json(store.game_dir / FILE)
        sets = []
        for s in (data.get("sets") if isinstance(data, dict) else None) or []:   # an imported instance can carry any file
            if isinstance(s, dict) and isinstance(s.get("id"), str) and SET_ID.match(s["id"]) and isinstance(s.get("name"), str) and isinstance(s.get("mods"), list):
                sets.append({"id": s["id"], "name": s["name"][:MAX_NAME], "mods": [m for m in s["mods"] if isinstance(m, str) and ID.match(m)]})
        previous = data.get("previous") if isinstance(data, dict) else None
        return {"sets": sets[:MAX_SETS], "previous": [m for m in previous if isinstance(m, str) and ID.match(m)] if isinstance(previous, list) else None}

    def _write(self, store: ModStore, data: dict) -> None:
        path = store.game_dir / FILE
        path.parent.mkdir(parents=True, exist_ok=True)
        write_json(path, data)

    def _known(self, store: ModStore) -> dict[str, dict]:
        return {r["id"]: r for r in store.rows() if r["id"] and r["toggle"]}

    def list(self, instance_id: str) -> dict:
        store = self.native.mod_store(instance_id)
        data, known = self._read(store), self._known(store)
        on = read_enabled(store.game_dir) & set(known)
        entries = [{"id": VANILLA, "name": "Vanilla Horizon", "mods": [], "builtin": True}, *data["sets"]]
        for e in entries:
            e.update(active=set(e["mods"]) & set(known) == on, missing=[m for m in e["mods"] if m not in known], count=len(e["mods"]),
                     built=self.native.build_ready(store, [m for m in e["mods"] if m in known]))
        return {"sets": entries, "can_undo": data["previous"] is not None}

    def save(self, instance_id: str, name: object) -> dict:
        store = self.native.mod_store(instance_id)
        name = name.strip()[:MAX_NAME] if isinstance(name, str) else ""
        if not name:
            raise ValidationError("Give the set a name")
        data = self._read(store)
        if len(data["sets"]) >= MAX_SETS:
            raise ValidationError(f"An instance can keep {MAX_SETS} sets")
        if name.lower() in {s["name"].lower() for s in data["sets"]} | {"vanilla horizon"}:
            raise ValidationError("There is already a set with that name")
        known = self._known(store)
        entry = {"id": secrets.token_hex(4), "name": name, "mods": sorted(read_enabled(store.game_dir) & set(known))}
        data["sets"].append(entry)
        self._write(store, data)
        return entry

    def remove(self, instance_id: str, set_id: str) -> None:
        store = self.native.mod_store(instance_id)
        data = self._read(store)
        data["sets"] = [s for s in data["sets"] if s["id"] != set_id]
        self._write(store, data)

    def _apply(self, instance_id: str, store: ModStore, wanted: set[str], label: str) -> dict:
        if self.is_active(instance_id):
            raise ValidationError("Stop the game before switching mods")
        known = self._known(store)
        before = sorted(read_enabled(store.game_dir) & set(known))
        set_many(store.game_dir, {m: m in wanted for m in known})
        built = self.native.adopt_build(instance_id)
        self.audit.record("horizon_set_switched", instance=instance_id, set=label[:48], mods=len(wanted & set(known)))
        return {"before": before, "built": built, "missing": sorted(wanted - set(known))}

    def switch(self, instance_id: str, set_id: str) -> dict:
        store = self.native.mod_store(instance_id)
        data = self._read(store)
        if set_id == VANILLA:
            target, label = [], "Vanilla Horizon"
        else:
            found = next((s for s in data["sets"] if s["id"] == set_id), None)
            if found is None:
                raise NotFoundError("That set is no longer there")
            target, label = found["mods"], found["name"]
        result = self._apply(instance_id, store, set(target), label)
        self._write(store, {**data, "previous": result.pop("before")})
        return {**result, "name": label}

    def undo(self, instance_id: str) -> dict:
        store = self.native.mod_store(instance_id)
        data = self._read(store)
        if data["previous"] is None:
            raise NotFoundError("There is no switch to undo")
        result = self._apply(instance_id, store, set(data["previous"]), "previous")
        self._write(store, {**data, "previous": None})
        result.pop("before")
        return result

    def keep_builds(self, instance_id: str) -> list[set[str]]:
        """The native mod ids of each saved set: their builds survive pruning, so switching back costs nothing."""
        store = ModStore(self.native.instances.game_dir(instance_id))
        return [set(s["mods"]) for s in self._read(store)["sets"]]
