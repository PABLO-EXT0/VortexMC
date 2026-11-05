"""Screenshots of any instance: `<game folder>/screenshots/`. Java Edition and Horizon both write there (Horizon: F2, vanilla's
file name, chat.rs `take_screenshot`, plus an HDR copy `<name>-hdr.png` when HDR is on).

The UI only ever holds ids. An id is a hash of the file name, so it can only ever name a file found by listing the folder:
there is no way to build a path from one. Every file is checked by its bytes (`core/imagecheck`) before it is listed or served.
"""
from __future__ import annotations

import base64
import binascii
import hashlib
import logging
import os
import shutil
import tempfile
import time
import zipfile
from pathlib import Path

from ..core.errors import NotFoundError, ValidationError
from ..core.fsutil import read_json, replace_file, write_bytes, write_json
from ..core.imagecheck import PNG_MAGIC, image_facts, parse_head
from ..core.security import clean_file_name, safe_join
from .instances import Instances
from .trash import Trash

log = logging.getLogger(__name__)

EXT = {".png": "png", ".jpg": "jpeg", ".jpeg": "jpeg"}
MAX_SHOTS = 5000
MAX_EXPORT = 2000
HDR_SUFFIX = "-hdr"
WRITING_GRACE_S = 5.0           # a picture with no end marker yet is left alone this long
THUMB_MAX_SIDE = 640
THUMB_MAX_BYTES = 256 * 1024
THUMB_MAX_TEXT = (THUMB_MAX_BYTES * 4) // 3 + 8
WALLPAPER = "wallpaper.json"


def shot_id(name: str) -> str:
    return hashlib.sha256(name.encode("utf-8", "surrogateescape")).hexdigest()[:24]


def png_size(path: Path) -> tuple[int, int]:
    """(width, height) from a PNG's header, (0, 0) when it is not one."""
    facts = image_facts(path)
    return (facts.width, facts.height) if facts and facts.kind == "png" else (0, 0)


class Screenshots:
    def __init__(self, instances: Instances, trash: Trash, thumbs: Path | None = None, clock=None):
        self.instances, self.trash, self.thumbs = instances, trash, thumbs
        self._facts: dict[tuple, object] = {}
        self._clock = clock
        self.audit = None

    def folder(self, instance_id: str) -> Path:
        self.instances.get(instance_id)
        return self.instances.game_dir(instance_id) / "screenshots"

    # --- finding files ---
    def _stats(self, folder: Path) -> list[tuple[str, os.stat_result]]:
        """Plain image-named files directly in the folder. Subfolders (Horizon's `debug/`) and links are not screenshots."""
        found = []
        try:
            with os.scandir(folder) as it:
                for e in it:
                    try:
                        if e.name.startswith(".") or Path(e.name).suffix.lower() not in EXT or e.is_symlink() or not e.is_file(follow_symlinks=False):
                            continue
                        found.append((e.name, e.stat(follow_symlinks=False)))
                    except OSError:
                        continue
        except OSError:
            return []
        found.sort(key=lambda p: (-p[1].st_mtime, p[0]))
        return found[:MAX_SHOTS]

    def _checked(self, folder: Path, name: str, st: os.stat_result):
        key = (str(folder), name, st.st_mtime_ns, st.st_size)
        if key in self._facts:
            return self._facts[key]
        facts = image_facts(folder / name, st.st_size)
        if facts and facts.kind != EXT[Path(name).suffix.lower()]:
            facts = None      # the bytes disagree with the name: it would be served as the wrong type
        if len(self._facts) > MAX_SHOTS * 4:
            self._facts.clear()
        if facts is None or facts.complete:
            self._facts[key] = facts
        return facts

    def _now(self) -> float:
        return self._clock() if self._clock else time.time()

    def _row(self, instance_id: str, folder: Path, name: str, st: os.stat_result, names: set[str]) -> dict | None:
        facts = self._checked(folder, name, st)
        if facts is None or (not facts.complete and self._now() - st.st_mtime < WRITING_GRACE_S):
            return None
        stem, suffix = Path(name).stem, Path(name).suffix
        if stem.endswith(HDR_SUFFIX) and f"{stem[:-len(HDR_SUFFIX)]}{suffix}" in names:
            return None       # the HDR copy travels with its picture
        return {"id": shot_id(name), "name": name, "taken": st.st_mtime, "size": st.st_size, "width": facts.width, "height": facts.height,
                "hdr": f"{stem}{HDR_SUFFIX}{suffix}" in names, "thumb": self._thumb(instance_id, name, st).is_file() if self.thumbs else False}

    def list(self, instance_id: str, limit: int = 0) -> list[dict]:
        folder, out = self.folder(instance_id), []
        stats = self._stats(folder)
        names = {n for n, _ in stats}
        for name, st in stats:
            row = self._row(instance_id, folder, name, st, names)
            if row:
                out.append(row)
                if limit and len(out) >= limit:
                    break
        return out

    def latest(self, instance_id: str) -> dict | None:
        rows = self.list(instance_id, 1)
        return rows[0] if rows else None

    def signature(self, instance_id: str) -> str:
        """Changes when the folder does. Only stats files, so polling it every couple of seconds costs nothing."""
        stats = self._stats(self.folder(instance_id))
        return f"{len(stats)}:{stats[0][1].st_mtime_ns if stats else 0}:{sum(st.st_size for _, st in stats)}"

    def _find(self, instance_id: str, wanted: object) -> tuple[Path, os.stat_result]:
        if not isinstance(wanted, str) or len(wanted) != 24 or not all(c in "0123456789abcdef" for c in wanted):
            raise ValidationError("Pick a screenshot from the list")
        folder = self.folder(instance_id)
        for name, st in self._stats(folder):
            if shot_id(name) == wanted and self._checked(folder, name, st):
                return safe_join(folder, name), st
        raise NotFoundError("That screenshot is no longer there")

    def file(self, instance_id: str, wanted: object) -> Path:
        return self._find(instance_id, wanted)[0]

    def served(self, instance_id: str, token: str) -> Path | None:
        """For the UI server: `<id>` or `<id>.thumb`, or None for anything else."""
        try:
            if token.endswith(".thumb"):
                path, st = self._find(instance_id, token[:-6])
                thumb = self._thumb(instance_id, path.name, st)
                return thumb if self.thumbs and thumb.is_file() else None
            return self._find(instance_id, token)[0]
        except Exception:
            return None

    # --- thumbnails ---
    def _thumb(self, instance_id: str, name: str, st: os.stat_result) -> Path:
        key = hashlib.sha256(f"{name}|{st.st_mtime_ns}|{st.st_size}".encode("utf-8", "surrogateescape")).hexdigest()[:32]
        return self.thumbs / instance_id / f"{key}.jpg"

    def put_thumb(self, instance_id: str, wanted: object, encoded: object) -> bool:
        """Python has no image decoder here (no new dependency, and none wanted near hostile files), so the webview draws the
        small copy and this keeps it. What arrives is checked like any other image and can only land under its own hash."""
        if self.thumbs is None:
            return False
        path, st = self._find(instance_id, wanted)
        if not isinstance(encoded, str) or len(encoded) > THUMB_MAX_TEXT:
            raise ValidationError("That thumbnail is too large")
        try:
            raw = base64.b64decode(encoded, validate=True)
        except (binascii.Error, ValueError) as e:
            raise ValidationError("That thumbnail is damaged") from e
        found = parse_head(raw[:64 * 1024])
        if found is None or found[0] != "jpeg" or max(found[1], found[2]) > THUMB_MAX_SIDE or len(raw) > THUMB_MAX_BYTES:
            raise ValidationError("That thumbnail is not a small JPEG")
        write_bytes(self._thumb(instance_id, path.name, st), raw)
        return True

    # --- actions ---
    def _with_copy(self, path: Path) -> list[Path]:
        copy = path.with_name(f"{path.stem}{HDR_SUFFIX}{path.suffix}")
        return [path, copy] if not copy.is_symlink() and copy.is_file() else [path]

    def delete(self, instance_id: str, wanted: object) -> list[str]:
        """To the trash, HDR copy included. Returns the trash ids (the UI offers Undo with them)."""
        return [self.trash.put(kind="screenshot", source=p, label=p.name, instance_id=instance_id)["id"]
                for p in self._with_copy(self.file(instance_id, wanted))]

    def delete_many(self, instance_id: str, ids: list) -> list[str]:
        paths = [p for i in self._ids(ids) for p in self._with_copy(self.file(instance_id, i))]
        return [self.trash.put(kind="screenshot", source=p, label=p.name, instance_id=instance_id)["id"] for p in paths]

    @staticmethod
    def _ids(ids: object) -> list:
        if not isinstance(ids, list) or not ids or len(ids) > MAX_EXPORT:
            raise ValidationError("Pick some screenshots first")
        return list(dict.fromkeys(ids))

    def export_zip(self, instance_id: str, ids: list, target: Path) -> int:
        """Pictures are already compressed, so stored. Names are made safe, whatever the folder held."""
        paths = [self.file(instance_id, i) for i in self._ids(ids)]
        used: set[str] = set()
        with tempfile.NamedTemporaryFile(dir=target.parent, prefix=".shots-", suffix=".part", delete=False) as tmp:
            part = Path(tmp.name)
        try:
            with zipfile.ZipFile(part, "w", zipfile.ZIP_STORED, allowZip64=True) as zf:
                for path in paths:
                    name = clean_file_name(path.name, "screenshot.png")
                    stem, suffix, n = Path(name).stem, Path(name).suffix, 1
                    while name in used:
                        n += 1
                        name = f"{stem} ({n}){suffix}"
                    used.add(name)
                    zf.write(path, name)
            replace_file(part, target)
        finally:
            part.unlink(missing_ok=True)
        return len(paths)

    def save_copy(self, instance_id: str, wanted: object, target: Path) -> None:
        part = target.with_name(f".{target.name}.part")
        shutil.copyfile(self.file(instance_id, wanted), part)
        replace_file(part, target)

    # --- the Home picture ---
    def _wallpaper(self, instance_id: str) -> Path:
        return self.instances.game_dir(instance_id).parent / WALLPAPER

    def wallpaper(self, instance_id: str) -> dict | None:
        """The screenshot the player picked for Home, or None when there is none or it is gone."""
        data = read_json(self._wallpaper(instance_id))
        wanted = data.get("id") if isinstance(data, dict) else None
        if not isinstance(wanted, str):
            return None
        return next((r for r in self.list(instance_id) if r["id"] == wanted), None)

    def set_wallpaper(self, instance_id: str, wanted: str) -> None:
        if wanted:
            self.file(instance_id, wanted)
            write_json(self._wallpaper(instance_id), {"id": wanted})
        else:
            self._wallpaper(instance_id).unlink(missing_ok=True)


__all__ = ["EXT", "PNG_MAGIC", "Screenshots", "png_size", "shot_id"]
