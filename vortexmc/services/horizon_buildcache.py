"""Finished native builds: which ones fit which mods, and which are kept. Never compiles anything."""
from __future__ import annotations

from ..core.errors import ValidationError
from .horizon_build import VERSION, read_record, record_matches
from .horizon_store import ModStore


class BuildCache:
    """Part of HorizonNative."""

    def versions_for(self, instance_id: str) -> list[dict]:
        """Built games that hold exactly this instance's mods, newest first. No other build can play here."""
        _, store = self._instance(instance_id)
        try:
            pairs = [(n.id, sha) for _, n, sha in store.enabled_native()]
        except ValidationError:
            return []
        folder = self.builder.at.versions
        found = []
        for path in folder.iterdir() if folder.is_dir() else ():
            record = read_record(path) if VERSION.match(path.name) else None
            if pairs and record_matches(record, pairs):
                found.append((path.joinpath(".installed").stat().st_mtime, path.name, record))
        return [{"value": name, "label": f"Built on {r.get('base_title') or r.get('base')}", "version": name, "commit": str(r.get("horizon"))[:7], "prepared": True}
                for _, name, r in sorted(found, reverse=True)]

    def build_ready(self, store: ModStore, mods: list[str]) -> bool:
        """Is a build for exactly these mods, as they are now, already on disk? Empty = plain Horizon, always ready."""
        wanted = set(mods)
        try:
            pairs = [(n.id, sha) for _, n, sha in store.all_native() if n.id in wanted]
        except ValidationError:
            return False
        folder = self.builder.at.versions
        return not pairs or any(VERSION.match(p.name) and record_matches(read_record(p), pairs) for p in (folder.iterdir() if folder.is_dir() else ()))

    def adopt_build(self, instance_id: str) -> bool:
        """After the mods on changed: point at a finished build for them if one exists. Never compiles. True = ready to play."""
        instance, store = self._instance(instance_id)
        found = self.versions_for(instance_id)
        if str(instance.get("horizon_build") or ""):
            self.instances.update(instance_id, {"horizon_build": ""})
        if found:
            self._write_state(store, {**self._read_state(store), "version": found[0]["value"], "error": None})
            return True
        try:
            return not store.enabled_native()
        except ValidationError:
            return False

    def _played(self) -> set[str]:
        keep = set()
        for instance in self.instances.list()[0]:
            if instance.get("type") == "horizon":
                name = self._read_state(ModStore(self.instances.game_dir(instance["id"]))).get("version")
                if isinstance(name, str):
                    keep.add(name)
                sets = self.keep_sets(instance["id"])
                folder = self.builder.at.versions
                for path in folder.iterdir() if sets and folder.is_dir() else ():
                    ids = {m.get("id") for m in (read_record(path) or {}).get("mods", []) if isinstance(m, dict)} if VERSION.match(path.name) else None
                    if ids and ids in sets:
                        keep.add(path.name)
        return keep
