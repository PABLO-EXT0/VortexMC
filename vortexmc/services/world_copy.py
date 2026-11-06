"""Copying a world folder safely: scan, copy with progress, verify, and the volume/space questions around it.

A world is untrusted data (packs and other launchers fill saves/), so the scan refuses anything that is not a plain file
or folder: symlinks, Windows junctions, devices and pipes stop the transfer instead of being followed or skipped
quietly. File count, depth and size are capped. `session.lock` is the game's own lock file and is never copied.
Verification compares the file list and every size of the copy with the source before anything is renamed into place.
"""
from __future__ import annotations

import os
import shutil
import stat
import time
from collections import deque
from dataclasses import dataclass, field
from pathlib import Path
from typing import Callable

from ..core.errors import FileSystemError, ValidationError

MAX_FILES = 200_000
MAX_DEPTH = 64
MAX_BYTES = 1 << 42             # 4 TiB: a sanity wall, not a real limit
CHUNK = 1024 * 1024
SKIP = {"session.lock"}
SPACE_MARGIN = 256 * 1024 * 1024


class WorldLinkError(ValidationError):
    code = "world_has_links"


@dataclass
class Scan:
    files: dict[str, int] = field(default_factory=dict)    # posix path inside the world -> size
    dirs: list[str] = field(default_factory=list)
    bytes: int = 0

    @property
    def count(self) -> int:
        return len(self.files)


def _is_link(entry: os.DirEntry) -> bool:
    if entry.is_symlink():
        return True
    junction = getattr(entry, "is_junction", None)       # Python 3.12+; a junction is not a symlink to scandir
    return bool(junction and junction())


def scan(root: Path, max_files: int = MAX_FILES) -> Scan:
    """Every file and folder under root. Raises WorldLinkError on a link or special file, ValidationError on the caps."""
    try:
        if root.is_symlink() or not stat.S_ISDIR(root.lstat().st_mode):
            raise WorldLinkError("That world folder is a link. VortexMC only moves real folders.")
    except OSError as e:
        raise FileSystemError(f"Could not read {root.name}: {e}") from e
    out = Scan()
    stack: list[tuple[Path, str, int]] = [(root, "", 0)]
    while stack:
        folder, rel, depth = stack.pop()
        if depth > MAX_DEPTH:
            raise ValidationError("That world nests folders too deeply to copy safely")
        try:
            with os.scandir(folder) as it:
                entries = sorted(it, key=lambda e: e.name)
        except OSError as e:
            raise FileSystemError(f"Could not read a folder inside {root.name}: {e}") from e
        for e in entries:
            sub = f"{rel}/{e.name}" if rel else e.name
            if _is_link(e):
                raise WorldLinkError(f"The world contains a link ({sub[:80]}). Links are never followed out of a world, so it was not moved.",
                                     details={"path": sub[:200]})
            mode = e.stat(follow_symlinks=False).st_mode
            if stat.S_ISDIR(mode):
                out.dirs.append(sub)
                stack.append((Path(e.path), sub, depth + 1))
            elif stat.S_ISREG(mode):
                if depth == 0 and e.name in SKIP:
                    continue
                out.files[sub] = e.stat(follow_symlinks=False).st_size
                out.bytes += out.files[sub]
                if len(out.files) > max_files:
                    raise ValidationError(f"That world has more than {max_files} files, more than VortexMC copies in one go")
                if out.bytes > MAX_BYTES:
                    raise ValidationError("That world is too large to copy")
            else:
                raise WorldLinkError(f"The world contains a special file ({sub[:80]}) that cannot be copied.", details={"path": sub[:200]})
    return out


def verify(source: Scan, dest: Path) -> None:
    """The copy must have exactly the source's files with the same sizes."""
    got = scan(dest, max(MAX_FILES, source.count + 1))
    if got.files != source.files:
        missing = sorted(set(source.files) - set(got.files))[:3]
        changed = sorted(k for k in source.files if k in got.files and got.files[k] != source.files[k])[:3]
        extra = sorted(set(got.files) - set(source.files))[:3]
        raise FileSystemError("The copy does not match the original, so nothing was replaced. Check the free space and try again.",
                              details={"missing": missing, "changed": changed, "extra": extra})


class Meter:
    """Bytes moved across a whole transfer, with a speed over the last seconds and an ETA."""
    WINDOW = 4.0

    def __init__(self, total: int, report: Callable[[int, float], None] | None = None, clock=time.monotonic):
        self.total, self.done, self._report, self._clock = max(0, total), 0, report, clock
        self.samples: deque[tuple[float, int]] = deque()
        self._last = 0.0

    def add(self, n: int) -> None:
        self.done += n
        now = self._clock()
        if self._report and now - self._last >= 0.1:
            self._last = now
            self._report(self.done, self.speed(now))

    def speed(self, now: float | None = None) -> float:
        now = self._clock() if now is None else now
        self.samples.append((now, self.done))
        while len(self.samples) > 2 and now - self.samples[0][0] > self.WINDOW:
            self.samples.popleft()
        t0, b0 = self.samples[0]
        return max(0.0, (self.done - b0) / (now - t0)) if now > t0 else 0.0


def copy_world(src: Path, dest: Path, plan: Scan, meter: Meter | None, check: Callable[[], None]) -> None:
    """Copy the scanned files into dest (which must not exist). The caller removes dest on any failure."""
    dest.mkdir(parents=False)
    for d in sorted(plan.dirs, key=lambda p: p.count("/")):
        (dest / d).mkdir(exist_ok=True)
    for rel in plan.files:
        check()
        a, b = src.joinpath(*rel.split("/")), dest.joinpath(*rel.split("/"))
        try:
            if a.is_symlink():
                raise WorldLinkError(f"{rel[:80]} turned into a link during the copy")
            with open(a, "rb") as fin, open(b, "xb") as fout:
                while chunk := fin.read(CHUNK):
                    fout.write(chunk)
                    if meter:
                        meter.add(len(chunk))
                    check()
            shutil.copystat(a, b, follow_symlinks=False)
        except OSError as e:
            raise FileSystemError(f"Could not copy {rel[:80]}: {e}") from e


def same_volume(a: Path, b: Path) -> bool:
    """True when a rename between the two folders is atomic (same device)."""
    try:
        return os.stat(_existing(a)).st_dev == os.stat(_existing(b)).st_dev
    except OSError:
        return False


def free_space(path: Path) -> int:
    try:
        return shutil.disk_usage(_existing(path)).free
    except OSError:
        return 0


def _existing(path: Path) -> Path:
    p = path
    while not p.exists() and p.parent != p:
        p = p.parent
    return p


def human(n: float) -> str:
    for unit in ("B", "KB", "MB", "GB"):
        if n < 1024 or unit == "GB":
            return f"{n:.0f} {unit}" if unit == "B" else f"{n:.1f} {unit}"
        n /= 1024
    return f"{n:.1f} GB"


def rate_message(label: str, done: int, total: int, speed: float) -> str:
    """The tasks panel splits this at the part ending in /s: step on the left, speed and ETA on the right."""
    msg = f"{label}: {human(done)} of {human(total)}"
    if speed > 0:
        msg += f" · {human(speed)}/s · {int(max(0, total - done) / speed) + 1}s left"
    return msg
