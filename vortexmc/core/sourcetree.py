"""Reading a folder that belongs to another launcher. Everything here is read-only except `remove_source_file`, which
only the explicit "move" option reaches, after the copy has been committed.

Rules: a link or junction is never followed (even one that stays inside the folder: it is listed, not walked); only
regular files are opened (a FIFO would hang the read, a device never ends); names go through `safe_relative`; the scan
stops at its caps with a readable message; a credential file is never opened. A file is checked again when it is
copied, because the folder can change between the review and the copy.
"""
from __future__ import annotations

import hashlib
import os
import stat
from dataclasses import dataclass, field
from pathlib import Path
from typing import Callable, Iterable

from .errors import ValidationError
from .security import safe_join, safe_relative

MAX_SOURCE_FILES = 100_000
MAX_SOURCE_BYTES = 64 * 1024 ** 3
MAX_SOURCE_MEMBER = 4 * 1024 ** 3
MAX_DEPTH = 24
MAX_LISTED = 200
_REPARSE = 0x400          # FILE_ATTRIBUTE_REPARSE_POINT: junctions and other Windows links, on any Python version

# Accounts and sign-in data, by name, in any folder. Never opened, never copied, never listed by name.
CREDENTIAL_NAMES = {"accounts.json", "launcher_accounts.json", "launcher_accounts_microsoft_store.json", "launcher_msa_credentials.bin",
                    "launcher_msa_credentials.json", "launcher_msa_credentials_microsoft_store.bin", "launcher_entitlements.json",
                    "microsoft_accounts.json", "clientid.txt", "ias.json"}
SECRET_HINTS = ("token", "secret", "password", "apikey", "api_key", "credential", "session.json", ".pem", ".p12", ".pfx")


def is_credential_name(name: str) -> bool:
    low = name.lower()
    return low in CREDENTIAL_NAMES or low.startswith(("launcher_msa_", "launcher_accounts")) or any(h in low for h in SECRET_HINTS)


def is_link(st: os.stat_result) -> bool:
    """From an lstat: a symlink or (Windows) any reparse point. Works where DirEntry.is_junction does not exist."""
    return stat.S_ISLNK(st.st_mode) or bool(getattr(st, "st_file_attributes", 0) & _REPARSE)


@dataclass
class Walk:
    """What a scan found. `files` holds {path, size, mtime} in the order they were met."""
    files: list[dict] = field(default_factory=list)
    links: list[str] = field(default_factory=list)      # symlinks and junctions: not followed
    odd: list[str] = field(default_factory=list)        # pipes, sockets, devices, unusable names, too deep: left out
    secrets: int = 0                                    # credential files: left out, no names kept
    bytes: int = 0

    def add_link(self, rel: str) -> None:
        if len(self.links) < MAX_LISTED:
            self.links.append(rel)

    def add_odd(self, rel: str) -> None:
        if len(self.odd) < MAX_LISTED:
            self.odd.append(rel[:200])


def _take(walk: Walk, rel: str, st: os.stat_result, max_files: int, max_bytes: int, max_member: int) -> None:
    if len(walk.files) >= max_files:
        raise ValidationError(f"This folder has more than {max_files:,} files, which is too many to import.")
    if st.st_size > max_member:
        raise ValidationError(f"{rel[:80]} is too large to import.")
    walk.bytes += st.st_size
    if walk.bytes > max_bytes:
        raise ValidationError("This folder holds too much data to import.")
    walk.files.append({"path": rel, "size": st.st_size, "mtime": st.st_mtime_ns})


def walk_source(root: Path, tops: Iterable[str], *, skip: Callable[[str], bool] | None = None, max_files: int = MAX_SOURCE_FILES,
                max_bytes: int = MAX_SOURCE_BYTES, max_member: int = MAX_SOURCE_MEMBER) -> Walk:
    """Scan the named top-level entries of `root` without following anything. `skip(rel)` leaves a path out silently."""
    walk = Walk()
    limits = (max_files, max_bytes, max_member)
    for top in tops:
        stack = [(safe_relative(top), 0)]
        while stack:
            rel, depth = stack.pop()
            path = root.joinpath(*rel.split("/"))
            try:
                st = os.lstat(path)
            except OSError:
                continue
            if is_link(st):
                walk.add_link(rel)
            elif stat.S_ISDIR(st.st_mode):
                if depth >= MAX_DEPTH:
                    walk.add_odd(rel)
                    continue
                try:
                    names = sorted((e.name for e in os.scandir(path)), reverse=True)
                except OSError:
                    walk.add_odd(rel)
                    continue
                for name in names:
                    child = f"{rel}/{name}"
                    if skip is not None and skip(child):
                        continue
                    if is_credential_name(name):
                        walk.secrets += 1
                        continue
                    try:
                        stack.append((safe_relative(child), depth + 1))
                    except ValidationError:
                        walk.add_odd(child)
            elif not stat.S_ISREG(st.st_mode):
                walk.add_odd(rel)
            elif is_credential_name(path.name):
                walk.secrets += 1
            else:
                _take(walk, rel, st, *limits)
    return walk


def _open_flags() -> int:
    return os.O_RDONLY | getattr(os, "O_BINARY", 0) | getattr(os, "O_NOFOLLOW", 0) | getattr(os, "O_NONBLOCK", 0)


def copy_source_file(root: Path, rel: str, dest: Path, *, limit: int = MAX_SOURCE_MEMBER, tick: Callable[[int], None] | None = None) -> str:
    """Stream one regular file to `dest` (a new file) and return the sha1 of what was written. The source is opened
    read-only, without following a link, and checked again here: the review may be minutes old."""
    src = safe_join(root, rel)              # refuses a parent folder that has become a link out of the source
    before = os.lstat(src)
    if is_link(before) or not stat.S_ISREG(before.st_mode):
        raise ValidationError(f"{rel[:80]} changed into something that is not a file, so the import stopped.")
    dest.parent.mkdir(parents=True, exist_ok=True)
    fd = os.open(src, _open_flags())
    digest, written = hashlib.sha1(), 0
    try:
        with os.fdopen(fd, "rb") as f, open(dest, "xb") as out:
            st = os.fstat(f.fileno())
            if not stat.S_ISREG(st.st_mode):
                raise ValidationError(f"{rel[:80]} changed into something that is not a file, so the import stopped.")
            while chunk := f.read(1024 * 256):
                written += len(chunk)
                if written > limit:
                    raise ValidationError(f"{rel[:80]} is too large to import.")
                digest.update(chunk)
                out.write(chunk)
                if tick is not None:
                    tick(len(chunk))
    except BaseException:
        dest.unlink(missing_ok=True)
        raise
    os.utime(dest, ns=(st.st_mtime_ns, st.st_mtime_ns))     # worlds and screenshots sort by date
    return digest.hexdigest()


def remove_source_file(root: Path, rel: str, size: int, mtime: int) -> bool:
    """The "move" option's last step: delete one file that was copied, only if it is still exactly what was copied."""
    try:
        path = safe_join(root, rel)
        st = os.lstat(path)
        if is_link(st) or not stat.S_ISREG(st.st_mode) or st.st_size != size or st.st_mtime_ns != mtime:
            return False
        path.unlink()
        return True
    except (OSError, ValidationError):
        return False


def prune_empty(root: Path, rels: Iterable[str]) -> None:
    """Remove folders that the move left empty, deepest first. rmdir refuses anything with content; never `root`."""
    folders = {str(Path(r).parent.as_posix()) for r in rels}
    every = {"/".join(f.split("/")[:n]) for f in folders if f != "." for n in range(1, f.count("/") + 2)}
    for rel in sorted(every, key=lambda f: -f.count("/")):
        try:
            path = safe_join(root, rel)
            if not is_link(os.lstat(path)):
                path.rmdir()
        except (OSError, ValidationError):
            pass
