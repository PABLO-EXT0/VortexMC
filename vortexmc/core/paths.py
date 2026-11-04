"""Filesystem layout. Pure pathlib, no OS-specific tools."""
from __future__ import annotations

import os
import sys
from dataclasses import dataclass
from pathlib import Path

from .datadir import os_default_dir, read_pointer
from .errors import FileSystemError


def is_frozen() -> bool:
    return bool(getattr(sys, "frozen", False))


def default_data_dir() -> Path:
    """VORTEXMC_HOME (also what --home sets) wins; then the folder chosen in the app; then the per-OS default."""
    override = os.environ.get("VORTEXMC_HOME")
    if override:
        return Path(override).expanduser().resolve()
    base = os_default_dir()
    return read_pointer(base) or base


def package_dir() -> Path:
    """The `vortexmc` package directory (inside PyInstaller's bundle when frozen)."""
    if is_frozen():
        return Path(getattr(sys, "_MEIPASS", Path(sys.executable).parent)) / "vortexmc"
    return Path(__file__).resolve().parent.parent


def ui_dir() -> Path:
    return package_dir() / "ui"


def project_root() -> Path:
    """Where a user would drop .env / config.local.json."""
    if is_frozen():
        return Path(sys.executable).resolve().parent
    return package_dir().parent


@dataclass(frozen=True)
class Paths:
    root: Path

    @property
    def config_file(self) -> Path:
        return self.root / "config.json"

    @property
    def logs_dir(self) -> Path:
        return self.root / "logs"

    @property
    def cache_dir(self) -> Path:
        return self.root / "cache"

    @property
    def db_file(self) -> Path:
        return self.cache_dir / "vortex.sqlite"

    @property
    def instances_dir(self) -> Path:
        return self.root / "instances"

    @property
    def runtimes_dir(self) -> Path:
        return self.root / "runtimes"

    @property
    def shared_dir(self) -> Path:
        """Assets/libraries/versions shared by all instances."""
        return self.root / "shared"

    @property
    def backups_dir(self) -> Path:
        return self.root / "backups"

    @property
    def tmp_dir(self) -> Path:
        return self.root / "tmp"

    @property
    def themes_dir(self) -> Path:
        """Exported theme JSON files."""
        return self.root / "themes"

    @property
    def exports_dir(self) -> Path:
        """Modpacks exported from instances."""
        return self.root / "exports"

    @property
    def backgrounds_dir(self) -> Path:
        """User background images, served to the UI under /media/."""
        return self.root / "backgrounds"

    @property
    def updates_dir(self) -> Path:
        """Launcher updates are staged and verified here before anything runs."""
        return self.root / "updates"

    @property
    def trash_dir(self) -> Path:
        """Deleted items wait here (moved, never hard-deleted) until they expire or the size cap pushes them out."""
        return self.root / "trash"

    @property
    def staging_dir(self) -> Path:
        """Partial downloads. A file only ever reaches its real place after its hash has been checked here."""
        return self.tmp_dir / "downloads"

    @property
    def audit_file(self) -> Path:
        return self.root / "audit.log"

    @property
    def downloads_db(self) -> Path:
        return self.cache_dir / "downloads.sqlite"

    def all_dirs(self) -> list[Path]:
        return [self.root, self.logs_dir, self.cache_dir, self.instances_dir,
                self.runtimes_dir, self.shared_dir, self.backups_dir, self.tmp_dir,
                self.themes_dir, self.backgrounds_dir, self.exports_dir, self.updates_dir,
                self.trash_dir, self.staging_dir]

    def ensure(self) -> None:
        for d in self.all_dirs():
            try:
                d.mkdir(parents=True, exist_ok=True)
            except OSError as e:
                raise FileSystemError(f"Cannot create folder {d}: {e}") from e

    def folder(self, key: str) -> Path | None:
        """Folders the UI is allowed to open."""
        return {
            "data": self.root, "logs": self.logs_dir, "instances": self.instances_dir,
            "backups": self.backups_dir, "cache": self.cache_dir, "themes": self.themes_dir,
            "exports": self.exports_dir, "updates": self.updates_dir, "trash": self.trash_dir,
        }.get(key)

    def as_dict(self) -> dict[str, str]:
        return {"data": str(self.root), "logs": str(self.logs_dir),
                "instances": str(self.instances_dir), "backups": str(self.backups_dir),
                "cache": str(self.cache_dir), "themes": str(self.themes_dir),
                "config": str(self.config_file)}
