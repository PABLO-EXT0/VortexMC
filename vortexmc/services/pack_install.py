"""Adding a pack from a file: checked as a zip, never unpacked, staged next to its target and moved in one step."""
from __future__ import annotations

import shutil
from pathlib import Path

from ..core.audit import AuditLog
from ..core.errors import ValidationError
from ..core.fsutil import replace_file
from ..core.security import clean_file_name, hash_file, safe_join
from .horizon_store import ModStore
from .instances import Instances
from .pack_meta import check_pack_zip
from .pack_scan import HSHADER, RESOURCE_DIR, SHADER_DIR

MAX_FILE = 1024 ** 3
TARGET = {"resourcepack": RESOURCE_DIR, "shader": SHADER_DIR}


def free_name(folder: Path, name: str) -> Path:
    target = folder / name
    stem, suffix = Path(name).stem, Path(name).suffix
    for n in range(2, 100):
        if not target.exists():
            return target
        target = folder / f"{stem} ({n}){suffix}"
    raise ValidationError("Too many packs with this name")


class PackInstall:
    def __init__(self, instances: Instances, audit: AuditLog, is_active):
        self.instances, self.audit, self.is_active = instances, audit, is_active

    def add(self, instance_id: str, kind: str, source: Path, name: str) -> dict:
        """`source` is a file the player chose or dropped; only `name`'s last part is used. Returns {id, title}."""
        if kind not in TARGET:
            raise ValidationError("kind must be resourcepack or shader")
        if self.is_active(instance_id):
            raise ValidationError("Stop the game first")
        instance = self.instances.get(instance_id)
        horizon = instance.get("type") == "horizon"
        game = self.instances.game_dir(instance_id)
        if source.stat().st_size > MAX_FILE:
            raise ValidationError("Pack files can be 1 GiB at most")
        name = clean_file_name(Path(name.replace("\\", "/")).name, "pack.zip")
        suffix = Path(name).suffix.lower()
        if horizon and kind == "shader":
            if suffix != HSHADER:
                raise ValidationError("Horizon's shader packs are .hshader files")
            info = ModStore(game).add(source, {"source": "local"})
            self.audit.record("pack_added", instance=instance_id, pack=info.id, kind=kind)
            return {"id": f"{SHADER_DIR}/{info.id}{HSHADER}", "title": info.name}
        if suffix != ".zip":
            raise ValidationError("Packs are .zip files")
        check_pack_zip(source, kind)
        folder = safe_join(game, TARGET[kind])
        folder.mkdir(parents=True, exist_ok=True)
        sha = hash_file(source)
        for existing in folder.glob("*.zip"):
            if existing.stat().st_size == source.stat().st_size and hash_file(existing) == sha:
                raise ValidationError(f"This pack is already installed as {existing.name}")
        target = free_name(folder, name)
        staged = target.with_name(f".{target.name}.part")
        try:
            shutil.copyfile(source, staged)
            replace_file(staged, target)
        finally:
            staged.unlink(missing_ok=True)
        self.audit.record("pack_added", instance=instance_id, pack=target.name, kind=kind)
        return {"id": f"{TARGET[kind]}/{target.name}", "title": target.stem}
