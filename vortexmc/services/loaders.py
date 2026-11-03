"""Loaders (Fabric, Quilt, Forge, NeoForge): install a profile once, then merge it onto the vanilla version at launch."""
from __future__ import annotations

import logging
import threading
from pathlib import Path

from ..core.errors import ValidationError, VortexError
from ..core.fsutil import read_json, write_bytes
from ..core.paths import Paths
from ..core.tasks import Task
from . import loader_install as inst
from .config_backup import backup_config
from .downloader import Downloader
from .instances import Instances
from .loader_meta import LOADERS, LoaderMeta, check_id, check_loader
from .mojang import Mojang

log = logging.getLogger(__name__)


def library_key(lib: dict) -> str:
    """group:artifact[:classifier]: two libraries with the same key are versions of one thing."""
    parts = str(lib.get("name", "")).split(":")
    key = ":".join(parts[:2])
    return f"{key}:{parts[3]}" if len(parts) > 3 else key


def merge_meta(parent: dict, child: dict) -> dict:
    """Vanilla version JSON plus a loader profile, the way the official launcher resolves inheritsFrom."""
    out = {**parent, "mainClass": child.get("mainClass") or parent["mainClass"]}
    seen: set[str] = set()
    libs = []
    for lib in [*(child.get("libraries") or []), *(parent.get("libraries") or [])]:
        if not isinstance(lib, dict):
            continue
        key = library_key(lib)
        if key in seen and key:
            continue
        seen.add(key)
        libs.append(lib)
    out["libraries"] = libs
    p_args, c_args = parent.get("arguments"), child.get("arguments")
    if isinstance(p_args, dict) or isinstance(c_args, dict):
        p_args, c_args = p_args if isinstance(p_args, dict) else {}, c_args if isinstance(c_args, dict) else {}
        out["arguments"] = {**p_args, "jvm": [*(p_args.get("jvm") or []), *(c_args.get("jvm") or [])],
                            "game": [*(p_args.get("game") or []), *(c_args.get("game") or [])]}
    if child.get("minecraftArguments"):
        out["minecraftArguments"] = child["minecraftArguments"]
    return out


class Loaders:
    def __init__(self, paths: Paths, downloader: Downloader, mojang: Mojang):
        self.dl, self.mojang = downloader, mojang
        self.meta = LoaderMeta(paths.cache_dir)
        self.root = paths.shared_dir / "loaders"
        self._lock = threading.Lock()

    # --- stored profiles ---
    def profile_file(self, loader: str, mc: str, version: str) -> Path:
        return self.root / check_loader(loader) / f"{check_id(mc, 'Minecraft version')}-{check_id(version, 'loader version')}.json"

    def read_profile(self, loader: str, mc: str, version: str) -> dict | None:
        data = read_json(self.profile_file(loader, mc, version))
        ok = isinstance(data, dict) and data.get("mainClass") and isinstance(data.get("libraries"), list)
        return data if ok else None

    def installed(self, loader: str, mc: str, version: str) -> bool:
        return self.read_profile(loader, mc, version) is not None

    # --- install ---
    def install(self, loader: str, mc: str, version: str, vanilla_meta: dict, java: str, task: Task,
                span: tuple[float, float] = (0.0, 1.0)) -> dict:
        """Make (loader, mc, version) usable. Reinstalls nothing that is already there."""
        name = LOADERS[check_loader(loader)]
        with self._lock:
            have = self.read_profile(loader, mc, version)
            if have:
                return have
            lo, hi = span
            if loader in ("fabric", "quilt"):
                task.update(lo, f"Getting the {name} profile")
                profile, raw = inst.fetch_profile(loader, mc, version)
            else:
                entry = self.meta.resolve(loader, mc, version)
                self.dl.run([self.mojang.client_item(vanilla_meta)], task, label="Minecraft", span=(lo, lo + (hi - lo) * 0.1))
                profile, raw = inst.run_installer(
                    loader, entry, mc, work=self.root / "work" / f"{loader}-{mc}-{version}", installers=self.root / "installers",
                    libraries=self.mojang.libraries_dir, vanilla_json=self.mojang.version_dir(mc) / f"{mc}.json",
                    vanilla_jar=self.mojang.client_jar(mc), java=java, dl=self.dl, task=task,
                    span=(lo + (hi - lo) * 0.1, hi))
            if profile.get("inheritsFrom") not in (None, mc):
                raise VortexError(f"That {name} build is for Minecraft {profile['inheritsFrom']}, not {mc}")
            write_bytes(self.profile_file(loader, mc, version), raw)
            return profile

    def prepare(self, instance: dict, vanilla_meta: dict, java: str, task: Task, span: tuple[float, float]) -> dict:
        """The version JSON to launch an instance with: vanilla, or vanilla merged with its loader."""
        loader, version = instance.get("loader") or "", instance.get("loader_version") or ""
        if not loader:
            return vanilla_meta
        if not version:
            raise ValidationError("This instance has a loader but no loader version. Choose one on the instance page.")
        profile = self.install(loader, instance["mc_version"], version, vanilla_meta, java, task, span)
        return merge_meta(vanilla_meta, profile)

    # --- switching ---
    def switch(self, instances: Instances, instance: dict, loader: str, version: str, java: str, task: Task) -> dict:
        """Back up config, install, then record the choice. Nothing changes if the install fails."""
        loader = loader or ""
        if loader:
            check_loader(loader)
        mc = instance["mc_version"]
        if instance.get("type") == "horizon":
            raise ValidationError("Horizon instances do not use mod loaders")
        entry = self.meta.resolve(loader, mc, version) if loader else None
        chosen = entry["version"] if entry else ""
        if (instance.get("loader") or "", instance.get("loader_version") or "") == (loader, chosen):
            return instance
        task.update(0.0, "Backing up the config folder")
        was = f"{instance.get('loader') or 'vanilla'}-{instance.get('loader_version') or mc}"
        backup_config(instances.root / instance["id"], instances.folder(instance["id"]), was)
        task.check_cancelled()
        if loader:
            self.install(loader, mc, chosen, self.mojang.meta(mc), java, task, (0.05, 0.98))
        return instances.set_loader(instance["id"], loader, chosen)
