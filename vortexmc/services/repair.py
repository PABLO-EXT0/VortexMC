"""Repair an instance: check every game file against the official manifests and fetch only the bad ones again.

`local_state` is the quick look used before every launch (exists and size only, no network, no hashing).
`verify` is the real check behind the Repair button: full hashes, re-download through the Downloader (staged and
hash-verified), natives unpacked again. Loader reinstall keeps the old profile until the new one is in place, and
a config reset zips the config folder first (`restore_config` brings it back).
"""
from __future__ import annotations

import logging
import re
import shutil
import zipfile
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
from typing import Callable

from ..core.errors import NotFoundError, ValidationError, VortexError
from ..core.fsutil import inside, read_json
from ..core.security import check_zip, extract_member, safe_join
from ..core.tasks import Task
from .config_backup import backup_config
from .downloader import Item, is_valid
from .instances import Instances
from .loaders import Loaders, merge_meta
from . import mojang as mojang_mod
from .mojang import SHA1, Mojang

log = logging.getLogger(__name__)

BACKUP = re.compile(r"^config-\d{8}-\d{6}-[A-Za-z0-9._-]{1,60}\.zip\Z")
MAX_LISTED = 200
CHUNK = 256


def _short(path: Path) -> str:
    return path.name


class Repair:
    def __init__(self, instances: Instances, mojang: Mojang, loaders: Loaders, java_for: Callable, is_active: Callable[[str], bool]):
        self.instances, self.mojang, self.loaders, self.java_for, self.is_active = instances, mojang, loaders, java_for, is_active

    # --- the quick look ---
    def local_meta(self, instance: dict) -> tuple[dict | None, bool]:
        """(version JSON merged with the loader's profile, loader profile present). Local files only."""
        version = instance["mc_version"]
        try:
            meta = read_json(self.mojang.version_dir(version) / f"{version}.json")
        except VortexError:
            return None, False
        if not isinstance(meta, dict) or "mainClass" not in meta:
            return None, False
        loader, build = instance.get("loader") or "", instance.get("loader_version") or ""
        if not loader:
            return meta, True
        try:
            profile = self.loaders.read_profile(loader, version, build) if build else None
        except VortexError:
            profile = None
        return (merge_meta(meta, profile), True) if profile else (meta, False)

    def local_state(self, instance: dict) -> dict:
        """{installed, problems [{kind, name, reason}], counts}. Nothing installed yet is not a problem."""
        meta, loader_ok = self.local_meta(instance)
        if meta is None or (instance.get("loader") and not loader_ok):
            return {"installed": False, "problems": [], "counts": {"problems": 0}}
        problems: list[dict] = []

        def check(kind: str, path: Path, size: int | None) -> None:
            try:
                have = path.stat().st_size
            except OSError:
                problems.append({"kind": kind, "name": _short(path), "reason": "missing"})
                return
            if size is not None and have != size:
                problems.append({"kind": kind, "name": _short(path), "reason": "size"})
        try:
            client = self.mojang.client_item(meta)
            check("client", client.dest, client.size)
            libs = self.mojang.libraries(meta)
            for item in libs.items:
                check("library", item.dest, item.size)
            for path in libs.local:
                if not path.is_file():
                    problems.append({"kind": "loader", "name": _short(path), "reason": "missing"})
            natives = self.mojang.natives_dir(str(meta.get("id")))
            if libs.natives and not (natives.is_dir() and any(natives.iterdir())):
                problems.append({"kind": "natives", "name": "natives", "reason": "missing"})
            spec = meta.get("assetIndex") or {}
            index_file = inside(self.mojang.assets_dir / "indexes", f"{spec.get('id')}.json")
            index = read_json(index_file)
            objects = index.get("objects") if isinstance(index, dict) else None
            if not isinstance(objects, dict):
                problems.append({"kind": "asset", "name": "asset index", "reason": "missing"})
            else:
                root = self.mojang.assets_dir / "objects"
                for entry in objects.values():
                    digest = entry.get("hash", "") if isinstance(entry, dict) else ""
                    if SHA1.match(digest):
                        check("asset", root / digest[:2] / digest, entry.get("size"))
        except (VortexError, KeyError, TypeError, ValueError) as e:
            log.info("Local game file check could not finish: %s", e)
            problems.append({"kind": "client", "name": "version data", "reason": "damaged"})
        return {"installed": True, "problems": problems[:MAX_LISTED], "counts": {"problems": len(problems)}}

    # --- the real check ---
    def _idle(self, instance_id: str) -> dict:
        instance = self.instances.get(instance_id)
        if instance.get("type") == "horizon":
            raise ValidationError("Horizon repairs itself: use Prepare on the Horizon page.")
        if self.is_active(instance_id):
            raise ValidationError("Stop the game first")
        return instance

    def _find_bad(self, items: list[Item], task: Task, lo: float, hi: float) -> list[Item]:
        bad: list[Item] = []
        done = 0
        with ThreadPoolExecutor(8) as pool:
            for n in range(0, len(items), CHUNK):
                task.check_cancelled()
                part = items[n:n + CHUNK]
                bad.extend(it for it, ok in zip(part, pool.map(lambda i: is_valid(i, True), part)) if not ok)
                done += len(part)
                task.update(lo + (hi - lo) * done / max(1, len(items)), f"Checking files: {done}/{len(items)}")
        return bad

    def verify(self, instance_id: str, task: Task) -> dict:
        instance = self._idle(instance_id)
        version = instance["mc_version"]
        task.update(0.0, "Reading version data")
        meta = self.mojang.meta(version)
        if instance.get("loader"):
            java = self.java_for(instance, meta, task, (0.0, 0.05)) if instance["loader"] in ("forge", "neoforge") else ""
            meta = self._loader_meta(instance, meta, java, task, (0.05, 0.25))
        libs = self.mojang.libraries(meta)
        items = [self.mojang.client_item(meta), *libs.items]
        spec = meta.get("assetIndex")
        if not isinstance(spec, dict) or "url" not in spec or "id" not in spec:
            raise VortexError(f"The metadata for {version} has no asset index")
        index_file = inside(self.mojang.assets_dir / "indexes", f"{spec['id']}.json")
        log_spec = self.mojang.logging_item(meta)
        if log_spec:
            items.append(log_spec[0])
        self.mojang.dl.run([Item(spec["url"], index_file, spec.get("size"), spec.get("sha1"))], task, label="Asset index",
                           span=(0.25, 0.25), thorough=True)
        index = read_json(index_file)
        objects = index.get("objects") if isinstance(index, dict) else None
        if not isinstance(objects, dict):
            raise VortexError("The asset index is damaged and could not be replaced")
        for entry in objects.values():
            digest = entry.get("hash", "") if isinstance(entry, dict) else ""
            if SHA1.match(digest):
                rel = f"{digest[:2]}/{digest}"
                items.append(Item(f"{mojang_mod.RESOURCES_URL}/{rel}", inside(self.mojang.assets_dir / "objects", rel),
                                  entry.get("size"), digest))
        bad = self._find_bad(items, task, 0.25, 0.65)
        if bad:
            task.update(0.65, f"Downloading {len(bad)} file{'s' if len(bad) != 1 else ''} again")
            self.mojang.dl.run(bad, task, label="Repairing", span=(0.65, 0.92), thorough=True)
        task.check_cancelled()
        task.update(0.93, "Unpacking native libraries")
        shutil.rmtree(self.mojang.natives_dir(version), ignore_errors=True)
        self.mojang.extract_natives(version, libs.natives)
        missing = [p for p in libs.local if not p.is_file()]
        if missing:
            raise VortexError("The loader's own files are still missing. Use Reinstall loader.")
        message = f"Checked {len(items)} files, repaired {len(bad)}" if bad else f"All {len(items)} files are fine"
        task.update(1.0, message)
        return {"checked": len(items), "repaired": len(bad), "names": [_short(i.dest) for i in bad[:10]]}

    def check_files(self, instance_id: str, task: Task) -> dict:
        """Read-only integrity check (the "Verify files" button): hashes everything `verify` would, changes nothing and
        downloads nothing. {installed, checked, damaged: [{name, kind, reason}], damaged_count}."""
        instance = self._idle(instance_id)
        meta, loader_ok = self.local_meta(instance)
        if meta is None or (instance.get("loader") and not loader_ok):
            return {"installed": False, "checked": 0, "damaged": [], "damaged_count": 0}
        task.update(0.0, "Reading version data")
        libs = self.mojang.libraries(meta)
        items, kinds = [self.mojang.client_item(meta)], {}
        kinds[items[0].dest] = "client"
        for it in libs.items:
            items.append(it)
            kinds[it.dest] = "library"
        log_spec = self.mojang.logging_item(meta)
        if log_spec:
            items.append(log_spec[0])
        index = read_json(inside(self.mojang.assets_dir / "indexes", f"{(meta.get('assetIndex') or {}).get('id')}.json"))
        objects = index.get("objects") if isinstance(index, dict) else None
        damaged: list[dict] = []
        if not isinstance(objects, dict):
            damaged.append({"name": "asset index", "kind": "asset", "reason": "missing"})
        else:
            for entry in objects.values():
                digest = entry.get("hash", "") if isinstance(entry, dict) else ""
                if SHA1.match(digest):
                    rel = f"{digest[:2]}/{digest}"
                    it = Item(f"{mojang_mod.RESOURCES_URL}/{rel}", inside(self.mojang.assets_dir / "objects", rel), entry.get("size"), digest)
                    items.append(it)
                    kinds[it.dest] = "asset"
        bad = self._find_bad(items, task, 0.05, 0.95)
        damaged += [{"name": _short(i.dest), "kind": kinds.get(i.dest, "other"), "reason": "changed" if i.dest.exists() else "missing"} for i in bad]
        damaged += [{"name": _short(p), "kind": "loader", "reason": "missing"} for p in libs.local if not p.is_file()]
        return {"installed": True, "checked": len(items), "damaged": damaged[:MAX_LISTED], "damaged_count": len(damaged)}

    # --- loader ---
    def _loader_meta(self, instance: dict, vanilla: dict, java: str, task: Task, span: tuple[float, float]) -> dict:
        """Merged version JSON; a loader whose profile is gone or whose local files are missing is installed again."""
        meta = self.loaders.prepare(instance, vanilla, java, task, span)
        if any(not p.is_file() for p in self.mojang.libraries(meta).local):
            self._reinstall(instance, vanilla, java, task, span)
            meta = self.loaders.prepare(instance, vanilla, java, task, span)
        return meta

    def _reinstall(self, instance: dict, vanilla: dict, java: str, task: Task, span: tuple[float, float]) -> None:
        loader, build, mc = instance["loader"], instance["loader_version"], instance["mc_version"]
        profile = self.loaders.profile_file(loader, mc, build)
        old = profile.with_name(profile.name + ".bak")
        if profile.exists():
            profile.replace(old)
        try:
            self.loaders.install(loader, mc, build, vanilla, java, task, span)
        except BaseException:
            if old.exists():
                old.replace(profile)
            raise
        old.unlink(missing_ok=True)

    def reinstall_loader(self, instance_id: str, task: Task) -> dict:
        instance = self._idle(instance_id)
        if not instance.get("loader"):
            raise ValidationError("This instance has no mod loader to reinstall")
        task.update(0.0, "Reading version data")
        vanilla = self.mojang.meta(instance["mc_version"])
        java = self.java_for(instance, vanilla, task, (0.0, 0.05)) if instance["loader"] in ("forge", "neoforge") else ""
        self._reinstall(instance, vanilla, java, task, (0.05, 1.0))
        task.update(1.0, "Loader reinstalled")
        return {"loader": instance["loader"], "version": instance["loader_version"]}

    # --- config ---
    def reset_config(self, instance_id: str) -> dict:
        """Zip the config folder, then empty it. Returns the backup's name (for `restore_config`)."""
        instance = self._idle(instance_id)
        game = self.instances.folder(instance_id)
        backup = backup_config(self.instances.root / instance_id, game, "reset")
        if backup is None:
            raise ValidationError("There is no config to reset yet")
        shutil.rmtree(game / "config", ignore_errors=True)
        return {"backup": backup.name, "name": instance["name"]}

    def restore_config(self, instance_id: str, backup: str) -> dict:
        instance = self._idle(instance_id)
        if not isinstance(backup, str) or not BACKUP.match(backup):
            raise ValidationError("Bad backup name")
        archive = self.instances.root / instance_id / "backups" / backup
        if not archive.is_file():
            raise NotFoundError("That backup is gone")
        game = self.instances.folder(instance_id)
        if (game / "config").is_dir() and any((game / "config").rglob("*")):
            backup_config(self.instances.root / instance_id, game, "before-restore")   # never lose what is there now
        shutil.rmtree(game / "config", ignore_errors=True)
        try:
            with zipfile.ZipFile(archive) as zf:
                for info in check_zip(zf):
                    if info.filename.split("/")[0] == "config":
                        extract_member(zf, info, safe_join(game, info.filename))
        except (zipfile.BadZipFile, OSError) as e:
            raise VortexError(f"Could not restore the config: {e}") from e
        return {"name": instance["name"]}
