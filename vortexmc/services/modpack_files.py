"""Pack archives waiting for review: picked from disk or downloaded, held under a handle for a while.

A picked file is copied into the temp folder first, so what was reviewed is exactly what gets installed even if the
original changes meanwhile. The UI only ever sees the handle and a file name, never a path.
"""
from __future__ import annotations

import logging
import re
import shutil
import threading
import time
import uuid
from pathlib import Path

from ..core.errors import FileSystemError, NotFoundError, ValidationError
from .downloader import Downloader, Item

log = logging.getLogger(__name__)

HANDLE = re.compile(r"^[0-9a-f]{16}\Z")
MAX_PACK_BYTES = 1024 ** 3
TTL = 3600
EXTENSIONS = (".mrpack", ".zip")


class PackFiles:
    def __init__(self, tmp: Path, dl: Downloader):
        self.tmp, self.dl = tmp, dl
        self._items: dict[str, dict] = {}
        self._lock = threading.Lock()
        self._sweep_disk()

    def _sweep_disk(self) -> None:
        """Archives left behind by a crash."""
        for f in self.tmp.glob("modpack-*.zip") if self.tmp.is_dir() else []:
            try:
                if time.time() - f.stat().st_mtime > 86400:
                    f.unlink()
            except OSError:
                pass

    def _purge(self) -> None:
        with self._lock:
            old = [h for h, e in self._items.items() if time.time() - e["time"] > TTL]
        for h in old:
            self.drop(h)

    def new(self, name: str, origin: dict) -> tuple[str, Path]:
        self._purge()
        handle = uuid.uuid4().hex[:16]
        path = self.tmp / f"modpack-{handle}.zip"
        with self._lock:
            self._items[handle] = {"path": path, "name": name[:100], "origin": origin, "time": time.time(), "pack": None, "resolved": None}
        return handle, path

    def get(self, handle: object) -> dict:
        if not isinstance(handle, str) or not HANDLE.match(handle):
            raise ValidationError("Bad modpack handle")
        with self._lock:
            entry = self._items.get(handle)
        if entry is None or not entry["path"].is_file():
            raise NotFoundError("That modpack is no longer available. Pick or download it again.")
        return entry

    def drop(self, handle: object) -> None:
        with self._lock:
            entry = self._items.pop(handle, None) if isinstance(handle, str) else None
        if entry:
            entry["path"].unlink(missing_ok=True)

    # --- sources ---
    def from_disk(self, src: Path) -> dict:
        try:
            size = src.stat().st_size
        except OSError as e:
            raise ValidationError(f"Could not read that file: {e}") from e
        if not src.is_file() or src.suffix.lower() not in EXTENSIONS:
            raise ValidationError("Pick a .mrpack (Modrinth) or .zip (CurseForge) modpack file")
        if size > MAX_PACK_BYTES:
            raise ValidationError("That file is larger than 1 GB, which is too big for a modpack")
        handle, dest = self.new(src.name, {"source": "file"})
        try:
            self.tmp.mkdir(parents=True, exist_ok=True)
            shutil.copyfile(src, dest)
        except OSError as e:
            self.drop(handle)
            raise FileSystemError(f"Could not read {src.name}: {e}") from e
        return {"handle": handle, "name": src.name, "size": size}

    def download(self, handle: str, url: str, size, sha1, task) -> None:
        """Fetch the archive for a reserved handle. Hash and size are checked by the downloader."""
        dest = self.get_path(handle)
        try:
            self.dl.run([Item(url, dest, size if isinstance(size, int) else None, sha1 if isinstance(sha1, str) else None)], task,
                        label="Downloading the modpack", thorough=True)
        except BaseException:
            self.drop(handle)
            raise

    def set_origin(self, handle: str, **extra) -> None:
        with self._lock:
            self._items[handle]["origin"].update(extra)

    def get_path(self, handle: str) -> Path:
        with self._lock:
            return self._items[handle]["path"]
