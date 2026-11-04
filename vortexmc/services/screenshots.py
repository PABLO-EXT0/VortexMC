"""Screenshots of an instance: `minecraft/screenshots/*.png`. Names come from disk, so every name is checked again on use."""
from __future__ import annotations

import os
import struct
from pathlib import Path

from ..core.errors import ValidationError
from ..core.security import safe_join
from .instances import Instances
from .trash import Trash

EXT = {".png": "image/png", ".jpg": "image/jpeg", ".jpeg": "image/jpeg"}
MAX_SHOTS = 3000


def png_size(path: Path) -> tuple[int, int]:
    """(width, height) from a PNG's header, (0, 0) when it is not one."""
    try:
        with open(path, "rb") as f:
            head = f.read(24)
        if head[:8] == b"\x89PNG\r\n\x1a\n" and head[12:16] == b"IHDR":
            w, h = struct.unpack(">II", head[16:24])
            return (w, h) if 0 < w <= 65535 and 0 < h <= 65535 else (0, 0)
    except OSError:
        pass
    return 0, 0


class Screenshots:
    def __init__(self, instances: Instances, trash: Trash):
        self.instances, self.trash = instances, trash

    def folder(self, instance_id: str) -> Path:
        if self.instances.get(instance_id).get("type") == "horizon":
            raise ValidationError("Horizon keeps its screenshots in its own folder, so VortexMC does not list them here.")
        return self.instances.game_dir(instance_id) / "screenshots"

    def file(self, instance_id: str, name: object) -> Path:
        """One screenshot, contained in the folder, a real file (not a link) with an image extension."""
        if not isinstance(name, str) or "/" in name or "\\" in name or name.startswith(".") or Path(name).suffix.lower() not in EXT:
            raise ValidationError("Pick a screenshot from the list")
        path = safe_join(self.folder(instance_id), name)
        if path.is_symlink() or not path.is_file():
            raise ValidationError("That screenshot is no longer there")
        return path

    def served(self, instance_id: str, name: str) -> Path | None:
        """For the UI server: the file, or None for anything that is not a screenshot."""
        try:
            return self.file(instance_id, name)
        except Exception:
            return None

    def list(self, instance_id: str) -> list[dict]:
        folder, found = self.folder(instance_id), []
        if not folder.is_dir():
            return found
        with os.scandir(folder) as it:
            for e in it:
                try:
                    if e.is_symlink() or not e.is_file(follow_symlinks=False) or Path(e.name).suffix.lower() not in EXT or e.name.startswith("."):
                        continue
                    st = e.stat(follow_symlinks=False)
                except OSError:
                    continue
                found.append({"name": e.name, "taken": st.st_mtime, "size": st.st_size})
        found.sort(key=lambda s: (-s["taken"], s["name"]))
        found = found[:MAX_SHOTS]
        for s in found:   # the grid reserves each tile's shape from these
            s["width"], s["height"] = png_size(folder / s["name"])
        return found

    def delete(self, instance_id: str, name: str) -> str:
        """Move a screenshot to the trash. Returns the trash id (the UI offers Undo with it)."""
        path = self.file(instance_id, name)
        return self.trash.put(kind="screenshot", source=path, label=path.name, instance_id=instance_id)["id"]
