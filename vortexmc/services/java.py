"""Java manager: pick the Java a version asks for, or install Temurin from Adoptium."""
from __future__ import annotations

import logging
import platform
import shutil
import sys
import tarfile
import uuid
import zipfile
from pathlib import Path
from urllib.parse import urlencode

from ..core.errors import FileSystemError, NetworkError, NotFoundError, ValidationError, VortexError
from ..core.fsutil import read_json, write_json
from ..core.paths import Paths
from ..core.tasks import Task
from .downloader import Downloader, Item
from .java_detect import EXE, normal_arch, probe, system_candidates
from .net import fetch_json

log = logging.getLogger(__name__)

ADOPTIUM = "https://api.adoptium.net/v3"
MARKER = "vortexmc-runtime.json"
SAFE_TAR = {"filter": "data"} if hasattr(tarfile, "data_filter") else {}  # before 3.11.4: names checked only


def adoptium_os() -> str:
    return {"win32": "windows", "darwin": "mac"}.get(sys.platform, "linux")


def host_arch() -> str:
    arch = normal_arch(platform.machine().lower())
    return {"i386": "x86", "i686": "x86", "armv7l": "arm"}.get(arch, arch)


def needs_x64(meta: dict) -> bool:
    """Arm Windows and Macs run versions without arm natives through x64 emulation."""
    if host_arch() != "aarch64" or sys.platform not in ("win32", "darwin"):
        return False
    return not any("arm64" in str(lib.get("name", "")) for lib in meta.get("libraries") or [])


def safe_extract(archive: Path, dest: Path) -> None:
    root = dest.resolve()
    def check(name: str) -> None:
        if not (root / name).resolve().is_relative_to(root):
            raise FileSystemError(f"Unsafe path in Java archive: {name}")
    try:
        if archive.name.endswith(".zip"):
            with zipfile.ZipFile(archive) as z:
                for n in z.namelist():
                    check(n)
                z.extractall(dest)
        else:
            with tarfile.open(archive) as t:
                for m in t.getmembers():
                    check(m.name)
                t.extractall(dest, **SAFE_TAR)
    except (OSError, zipfile.BadZipFile, tarfile.TarError) as e:
        raise FileSystemError(f"Could not unpack Java: {e}") from e


def find_java(root: Path) -> Path | None:
    hits = sorted(root.rglob(EXE), key=lambda p: len(p.parts))
    return next((p for p in hits if p.parent.name == "bin"), None)


class JavaManager:
    def __init__(self, paths: Paths, downloader: Downloader):
        self.paths = paths
        self.dl = downloader

    def managed(self) -> list[dict]:
        out = []
        root = self.paths.runtimes_dir
        for d in sorted(root.iterdir()) if root.is_dir() else []:
            meta = read_json(d / MARKER)
            if isinstance(meta, dict) and "path" in meta and Path(meta["path"]).is_file():
                out.append({**meta, "id": d.name, "managed": True})
        return out

    def list(self) -> list[dict]:
        managed = self.managed()
        known = {Path(j["path"]).resolve() for j in managed}
        systems = (probe(p) for p in system_candidates() if p not in known)
        found = [{**j, "id": j["path"], "managed": False} for j in systems if j]
        return sorted(managed + found, key=lambda j: (-j["major"], not j["managed"]))

    def find(self, major: int, arch: str) -> dict | None:
        """Managed first, then system. Exact major only: Mojang's choice is what is tested."""
        for j in self.managed():
            if j["major"] == major and j["arch"] == arch:
                return j
        for path in system_candidates():
            j = probe(path)
            if j and j["major"] == major and j["arch"] == arch:
                return j
        return None

    def ensure(self, major: int, meta: dict, task: Task | None, span: tuple[float, float]) -> dict:
        arch = "x64" if needs_x64(meta) else host_arch()
        found = self.find(major, arch)
        if found:
            return found
        if task:
            task.update(span[0], f"Installing Java {major}")
        return self.install(major, task, arch=arch, span=span)

    def _release(self, major: int, arch: str) -> dict | None:
        """Newest GA build, preferring the smaller JRE. Older majors may only ship a JDK."""
        for image in ("jre", "jdk"):
            query = urlencode({"architecture": arch, "image_type": image, "os": adoptium_os(), "vendor": "eclipse"})
            try:
                data, _ = fetch_json(f"{ADOPTIUM}/assets/latest/{major}/hotspot?{query}")
            except NetworkError as e:
                if "replied 404" in e.message:
                    continue
                raise
            if isinstance(data, list) and data:
                return data[0]
        return None

    def install(self, major: int, task: Task | None = None, *, arch: str | None = None,
                span: tuple[float, float] = (0.0, 1.0)) -> dict:
        arch = arch or host_arch()
        release = self._release(major, arch)
        if release is None and arch == "aarch64" and sys.platform in ("win32", "darwin"):
            arch = "x64"  # e.g. Java 8 on Apple silicon: run under emulation
            release = self._release(major, arch)
        if release is None:
            raise VortexError(f"Temurin has no Java {major} build for this system. "
                              "Install it yourself and set its path in the instance settings.")
        try:
            package = release["binary"]["package"]
            url, name, size, sha256 = package["link"], package["name"], package.get("size"), package["checksum"]
        except (KeyError, TypeError) as e:
            raise NetworkError("Adoptium sent an unexpected response") from e
        if "/" in name or "\\" in name:
            raise NetworkError("Adoptium sent an unexpected file name")

        archive = self.paths.tmp_dir / name
        self.dl.run([Item(url, archive, size, sha256=sha256)], task, label=f"Java {major}",
                    span=(span[0], span[0] + (span[1] - span[0]) * 0.85), thorough=True)
        if task:
            task.update(None, f"Unpacking Java {major}")
            task.check_cancelled()

        target = self.paths.runtimes_dir / f"temurin-{major}-{arch}"
        work = self.paths.runtimes_dir / f".unpack-{uuid.uuid4().hex[:8]}"
        try:
            work.mkdir(parents=True)
            safe_extract(archive, work)
            if target.exists():
                shutil.rmtree(target)
            work.rename(target)
        except OSError as e:
            raise FileSystemError(f"Could not install Java {major}: {e}") from e
        finally:
            shutil.rmtree(work, ignore_errors=True)
            archive.unlink(missing_ok=True)

        java = find_java(target)
        info = probe(java) if java else None
        if info is None:
            shutil.rmtree(target, ignore_errors=True)
            raise VortexError(f"The downloaded Java {major} does not run on this system")
        info["release"] = str(release.get("release_name", ""))
        write_json(target / MARKER, info)
        return {**info, "id": target.name, "managed": True}

    def remove(self, runtime_id: str) -> None:
        if "/" in runtime_id or "\\" in runtime_id or runtime_id.startswith("."):
            raise ValidationError("Only runtimes installed by VortexMC can be removed")
        path = self.paths.runtimes_dir / runtime_id
        if not (path / MARKER).is_file():
            raise NotFoundError("That runtime is not installed")
        try:
            shutil.rmtree(path)
        except OSError as e:
            raise FileSystemError(f"Could not remove {runtime_id}. Is a game using it? ({e})") from e
