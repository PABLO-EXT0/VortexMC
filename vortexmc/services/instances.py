"""Instances: a folder holding instance.json and the game directory."""
from __future__ import annotations

import logging
import re
import shlex
import shutil
import sys
import threading
import time
import uuid
from pathlib import Path
from typing import Any

from ..core.errors import FileSystemError, NotFoundError, ValidationError
from ..core.fsutil import read_json_backup, write_json

log = logging.getLogger(__name__)

ID = re.compile(r"^[a-z0-9][a-z0-9-]{0,63}\Z")
DEFAULT_MEMORY = 4096
MEMORY_RANGE = (512, 262144)
SIZE_RANGE = (320, 16384)
HORIZON_MINECRAFT = "26.3"  # a label until a build states its own pin


def split_args(text: str) -> list[str]:
    """Shell-style words. Backslashes stay literal on Windows, where they are path separators."""
    try:
        return shlex.split(text.replace("\\", "\\\\") if sys.platform == "win32" else text)
    except ValueError as e:
        raise ValidationError(f"JVM arguments: {e}") from e


def _number(value: Any) -> float:
    return float(value) if isinstance(value, (int, float)) and not isinstance(value, bool) else 0.0


def _clean_name(value: Any) -> str:
    name = value.strip() if isinstance(value, str) else ""
    if not name or len(name) > 64:
        raise ValidationError("Give the instance a name of up to 64 characters")
    return name


def _whole(value: Any, label: str, lo: int, hi: int) -> int:
    if isinstance(value, bool) or not isinstance(value, int) or not lo <= value <= hi:
        raise ValidationError(f"{label} must be a whole number from {lo} to {hi}")
    return value


def _clean(field: str, value: Any) -> Any:
    if field == "name":
        return _clean_name(value)
    if field == "memory_mb":
        return _whole(value, "Memory", *MEMORY_RANGE)
    if field in ("width", "height"):
        return 0 if value in (0, None) else _whole(value, field.capitalize(), *SIZE_RANGE)
    if field == "java_path":
        if not isinstance(value, str) or len(value) > 1024:
            raise ValidationError("Java path must be text")
        return value.strip()
    if field == "jvm_args":
        if not isinstance(value, str) or len(value) > 4000:
            raise ValidationError("JVM arguments must be text")
        split_args(value)
        return value.strip()
    if field == "horizon_build":
        if not isinstance(value, str) or len(value) > 64:
            raise ValidationError("Horizon build must be text")
        return value
    raise ValidationError(f"Unknown instance setting: {field}")


EDITABLE = ("name", "memory_mb", "width", "height", "java_path", "jvm_args", "horizon_build")


class Instances:
    def __init__(self, root: Path):
        self.root = root
        self._lock = threading.RLock()

    def _dir(self, instance_id: str) -> Path:
        if not ID.match(instance_id):
            raise ValidationError("Bad instance id")
        return self.root / instance_id

    def game_dir(self, instance_id: str) -> Path:
        return self._dir(instance_id) / "minecraft"

    def get(self, instance_id: str) -> dict:
        data = read_json_backup(self._dir(instance_id) / "instance.json")
        if not isinstance(data, dict) or data.get("id") != instance_id:
            raise NotFoundError("That instance no longer exists")
        return data

    def list(self) -> tuple[list[dict], list[str]]:
        """(instances, folders that could not be read), most recently played first."""
        found, broken = [], []
        if self.root.is_dir():
            for d in sorted(self.root.iterdir()):
                if not d.is_dir():
                    continue
                try:
                    found.append(self.get(d.name))
                except (NotFoundError, ValidationError):
                    broken.append(d.name)
        found.sort(key=lambda i: (-_number(i.get("last_played")), str(i.get("name", "")).lower()))
        return found, broken

    def create(self, name: Any, mc_version: str, memory_mb: Any = DEFAULT_MEMORY, kind: str = "vanilla",
               loader: str = "", loader_version: str = "") -> dict:
        name = _clean_name(name)
        memory = _clean("memory_mb", memory_mb)
        slug = re.sub(r"[^a-z0-9]+", "-", name.lower()).strip("-")[:40] or "instance"
        instance_id = f"{slug}-{uuid.uuid4().hex[:6]}"
        data = {"id": instance_id, "name": name, "type": kind, "mc_version": mc_version,
                "created": time.time(), "last_played": None, "playtime_s": 0, "sessions": 0, "longest_session_s": 0, "memory_mb": memory,
                "width": 0, "height": 0, "java_path": "", "jvm_args": "",
                "loader": loader, "loader_version": loader_version}
        if kind == "horizon":
            data["horizon_build"] = ""  # empty: the newest installed build
        with self._lock:
            try:
                self.game_dir(instance_id).mkdir(parents=True)
            except OSError as e:
                raise FileSystemError(f"Could not create the instance folder: {e}") from e
            write_json(self._dir(instance_id) / "instance.json", data, backup=True)
        return data

    def update(self, instance_id: str, patch: dict) -> dict:
        clean = {k: _clean(k, v) for k, v in patch.items()}
        with self._lock:
            data = {**self.get(instance_id), **clean}
            write_json(self._dir(instance_id) / "instance.json", data, backup=True)
            return data

    def set_loader(self, instance_id: str, loader: str, version: str) -> dict:
        with self._lock:
            data = {**self.get(instance_id), "loader": loader, "loader_version": version}
            write_json(self._dir(instance_id) / "instance.json", data, backup=True)
            return data

    def record_play(self, instance_id: str, seconds: float) -> None:
        with self._lock:
            try:
                data = self.get(instance_id)
                data["last_played"] = time.time()
                data["playtime_s"] = int(data.get("playtime_s") or 0) + int(seconds)
                data["sessions"] = int(data.get("sessions") or 0) + 1
                data["longest_session_s"] = max(int(data.get("longest_session_s") or 0), int(seconds))
                write_json(self._dir(instance_id) / "instance.json", data, backup=True)
            except Exception as e:  # stats must never turn a clean exit into an error
                log.warning("Could not record playtime: %s", e)

    def delete(self, instance_id: str) -> None:
        path = self._dir(instance_id)
        self.get(instance_id)
        try:
            with self._lock:
                shutil.rmtree(path)
        except OSError as e:
            raise FileSystemError(f"Could not delete the instance: {e}") from e

    def folder(self, instance_id: str) -> Path:
        self.get(instance_id)
        path = self.game_dir(instance_id)
        path.mkdir(parents=True, exist_ok=True)
        return path
