"""Mojang metadata: version manifest, version JSON, and what a version needs on disk."""
from __future__ import annotations

import logging
import re
import shutil
import time
import zipfile
from dataclasses import dataclass, field
from pathlib import Path
from typing import Any

from ..core.errors import FileSystemError, NetworkError, NotFoundError, VortexError
from ..core.fsutil import inside, read_json, write_bytes, write_json
from ..core.paths import Paths
from ..core.security import extract_member
from ..core.tasks import Task
from .downloader import Downloader, Item, is_valid
from .mojang_rules import OsInfo, allowed, current_os
from .net import fetch_json

log = logging.getLogger(__name__)

MANIFEST_URL = "https://piston-meta.mojang.com/mc/game/version_manifest_v2.json"
RESOURCES_URL = "https://resources.download.minecraft.net"
LIBRARIES_URL = "https://libraries.minecraft.net"
MANIFEST_TTL = 3600
VERSION_ID = re.compile(r"^[A-Za-z0-9][A-Za-z0-9._ +-]{0,63}\Z")
SHA1 = re.compile(r"^[0-9a-f]{40}\Z")
MAX_NATIVE = 256 * 1024 ** 2


def bad_meta(version: str, what: str) -> VortexError:
    return VortexError(f"The metadata for {version} is damaged or unsupported ({what})")


def maven_path(name: str) -> str:
    """group:artifact:version[:classifier] to its repository path."""
    parts = name.split(":")
    if len(parts) < 3:
        raise ValueError(name)
    group, artifact, version = parts[:3]
    suffix = f"-{parts[3]}" if len(parts) > 3 else ""
    return f"{group.replace('.', '/')}/{artifact}/{version}/{artifact}-{version}{suffix}.jar"


@dataclass
class Libraries:
    items: list[Item] = field(default_factory=list)
    classpath: list[Path] = field(default_factory=list)
    natives: list[tuple[Path, list[str]]] = field(default_factory=list)  # jar, excluded prefixes
    local: list[Path] = field(default_factory=list)  # made by a loader's installer, never downloaded


class Mojang:
    def __init__(self, paths: Paths, downloader: Downloader, os: OsInfo | None = None):
        self.paths = paths
        self.dl = downloader
        self.os = os or current_os()
        self.versions_dir = paths.shared_dir / "versions"
        self.libraries_dir = paths.shared_dir / "libraries"
        self.assets_dir = paths.shared_dir / "assets"
        self._manifest_file = paths.cache_dir / "version_manifest_v2.json"

    # --- manifest ---
    def manifest(self, refresh: bool = False) -> tuple[dict, bool]:
        """(manifest, stale). A stale copy stands in when Mojang cannot be reached."""
        cached = read_json(self._manifest_file)
        valid = isinstance(cached, dict) and isinstance(cached.get("versions"), list)
        if valid and not refresh:
            try:
                if time.time() - self._manifest_file.stat().st_mtime < MANIFEST_TTL:
                    return cached, False
            except OSError:
                pass
        try:
            data, _ = fetch_json(MANIFEST_URL)
            if not isinstance(data, dict) or not isinstance(data.get("versions"), list):
                raise NetworkError("Mojang sent an unexpected version list")
        except NetworkError:
            if valid:
                log.warning("Using cached version list")
                return cached, True
            raise
        write_json(self._manifest_file, data)
        return data, False

    def list_versions(self, refresh: bool = False) -> dict[str, Any]:
        data, stale = self.manifest(refresh)
        versions = [{"id": v["id"], "type": v.get("type", "release"), "released": v.get("releaseTime", "")}
                    for v in data["versions"] if isinstance(v, dict) and "id" in v and "url" in v]
        return {"versions": versions, "latest": data.get("latest") or {}, "stale": stale}

    def entry(self, version: str) -> dict:
        data, _ = self.manifest()
        for v in data["versions"]:
            if isinstance(v, dict) and v.get("id") == version:
                return v
        raise NotFoundError(f"Minecraft {version} is not in Mojang's version list")

    # --- version JSON ---
    def version_dir(self, version: str) -> Path:
        if not VERSION_ID.match(version):
            raise bad_meta(version, "invalid id")
        return self.versions_dir / version

    def meta(self, version: str) -> dict:
        path = self.version_dir(version) / f"{version}.json"
        local = read_json(path)
        try:
            entry = self.entry(version)
        except (NetworkError, NotFoundError):
            if isinstance(local, dict):
                return local  # offline or delisted, but installed before
            raise
        if isinstance(local, dict) and is_valid(Item("", path, sha1=entry.get("sha1")), True):
            return local
        data, raw = fetch_json(entry["url"], sha1=entry.get("sha1"))
        if not isinstance(data, dict) or "mainClass" not in data:
            raise bad_meta(version, "no main class")
        write_bytes(path, raw)  # byte for byte, so its hash keeps matching the manifest
        return data

    # --- what a version needs ---
    def client_jar(self, version: str) -> Path:
        return self.version_dir(version) / f"{version}.jar"

    def client_item(self, meta: dict) -> Item:
        version = meta.get("id", "?")
        client = (meta.get("downloads") or {}).get("client")
        if not isinstance(client, dict) or "url" not in client:
            raise bad_meta(version, "no client download")
        return Item(client["url"], self.client_jar(version), client.get("size"), client.get("sha1"))

    def _artifact(self, spec: dict) -> Item:
        return Item(spec["url"], inside(self.libraries_dir, spec["path"]), spec.get("size"), spec.get("sha1"))

    def libraries(self, meta: dict) -> Libraries:
        out = Libraries()
        features: dict[str, bool] = {}
        version = meta.get("id", "?")
        for lib in meta.get("libraries") or []:
            if not isinstance(lib, dict) or not allowed(lib.get("rules"), self.os, features):
                continue
            try:
                self._add_library(lib, out)
            except (KeyError, TypeError, ValueError, AttributeError) as e:
                raise bad_meta(version, f"library {lib.get('name')}: {e}") from e
        seen: set[Path] = set()
        out.classpath = [p for p in out.classpath if not (p in seen or seen.add(p))]
        return out

    def _add_library(self, lib: dict, out: Libraries) -> None:
        downloads = lib.get("downloads") or {}
        native_key = (lib.get("natives") or {}).get(self.os.name)
        artifact = downloads.get("artifact")
        if isinstance(artifact, dict) and artifact.get("url") == "":  # explicit empty: the loader's installer makes this file
            dest = inside(self.libraries_dir, artifact["path"])
            out.classpath.append(dest)
            out.local.append(dest)
        elif artifact:
            item = self._artifact(artifact)
            out.items.append(item)
            out.classpath.append(item.dest)
        elif not downloads and not native_key:  # plain maven coordinates (older or loader entries)
            path = maven_path(lib["name"])
            base = (lib.get("url") or LIBRARIES_URL).rstrip("/")
            dest = inside(self.libraries_dir, path)
            out.items.append(Item(f"{base}/{path}", dest, lib.get("size"), lib.get("sha1")))
            out.classpath.append(dest)
        if native_key:
            bits = "32" if self.os.arch == "x86" else "64"
            spec = downloads["classifiers"][native_key.replace("${arch}", bits)]
            item = self._artifact(spec)
            out.items.append(item)
            out.natives.append((item.dest, list((lib.get("extract") or {}).get("exclude") or [])))

    def logging_item(self, meta: dict) -> tuple[Item, str] | None:
        client = (meta.get("logging") or {}).get("client")
        if not isinstance(client, dict) or not isinstance(client.get("file"), dict):
            return None
        f = client["file"]
        dest = inside(self.assets_dir / "log_configs", f["id"])
        return Item(f["url"], dest, f.get("size"), f.get("sha1")), client.get("argument", "")

    # --- assets ---
    def install_assets(self, meta: dict, game_dir: Path, task: Task | None, span: tuple[float, float]) -> None:
        version = meta.get("id", "?")
        spec = meta.get("assetIndex")
        if not isinstance(spec, dict) or "url" not in spec or "id" not in spec:
            raise bad_meta(version, "no asset index")
        index_file = inside(self.assets_dir / "indexes", f"{spec['id']}.json")
        self.dl.run([Item(spec["url"], index_file, spec.get("size"), spec.get("sha1"))], task,
                    label="Asset index", span=(span[0], span[0]),
                    thorough=True)  # a republished index can keep its id and size
        index = read_json(index_file)
        objects = index.get("objects") if isinstance(index, dict) else None
        if not isinstance(objects, dict):
            index_file.unlink(missing_ok=True)
            raise bad_meta(version, "asset index")
        items = []
        for entry in objects.values():
            digest = entry.get("hash", "") if isinstance(entry, dict) else ""
            if not SHA1.match(digest):
                raise bad_meta(version, "asset hash")
            rel = f"{digest[:2]}/{digest}"
            items.append(Item(f"{RESOURCES_URL}/{rel}", inside(self.assets_dir / "objects", rel),
                              entry.get("size"), digest))
        self.dl.run(items, task, label="Assets", span=span)
        if index.get("virtual") or index.get("map_to_resources"):
            self._copy_legacy(objects, spec["id"], game_dir, bool(index.get("map_to_resources")))

    def _copy_legacy(self, objects: dict, index_id: str, game_dir: Path, to_resources: bool) -> None:
        """Very old versions read assets by name, not by hash."""
        root = game_dir / "resources" if to_resources else self.virtual_dir(index_id)
        for name, entry in objects.items():
            digest = entry["hash"]
            target = inside(root, name)
            if target.exists():
                continue
            target.parent.mkdir(parents=True, exist_ok=True)
            shutil.copyfile(self.assets_dir / "objects" / digest[:2] / digest, target)

    def virtual_dir(self, index_id: str) -> Path:
        return inside(self.assets_dir / "virtual", index_id)

    def natives_dir(self, version: str) -> Path:
        return self.version_dir(version) / "natives"

    def extract_natives(self, version: str, natives: list[tuple[Path, list[str]]]) -> Path:
        root = self.natives_dir(version)
        try:
            for sub in ("java", "jna", "lwjgl", "netty"):
                (root / sub).mkdir(parents=True, exist_ok=True)
            for jar, exclude in natives:
                with zipfile.ZipFile(jar) as z:
                    for info in z.infolist():
                        if info.is_dir() or any(info.filename.startswith(e) for e in exclude):
                            continue
                        target = inside(root, info.filename)
                        if target.exists() and target.stat().st_size == info.file_size:
                            continue
                        extract_member(z, info, target, limit=MAX_NATIVE)
                        shutil.copyfile(target, root / "java" / target.name)
        except (OSError, zipfile.BadZipFile) as e:
            raise FileSystemError(f"Could not unpack native libraries: {e}") from e
        return root

    # --- full install ---
    def install(self, meta: dict, game_dir: Path, task: Task | None, *,
                thorough: bool = False) -> tuple[Libraries, Item | None, str]:
        """Everything a version needs. Uses 0..0.9 of the task's progress."""
        libs = self.libraries(meta)
        log_spec = self.logging_item(meta)
        items = [self.client_item(meta), *libs.items]
        log_arg = ""
        log_item = None
        if log_spec:
            log_item, log_arg = log_spec
            items.append(log_item)
        self.dl.run(items, task, label="Game files", span=(0.0, 0.3), thorough=thorough)
        missing = [p.name for p in libs.local if not p.is_file()]
        if missing:
            raise VortexError(f"The loader is missing files it created at install ({', '.join(missing[:3])}). "
                              "Switch the loader again on the instance page to reinstall it.")
        self.install_assets(meta, game_dir, task, (0.3, 0.8))
        self.extract_natives(str(meta.get("id")), libs.natives)
        return libs, log_item, log_arg

