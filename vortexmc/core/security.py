"""Safety checks for data that arrives from outside: archives, paths from pack metadata, hosts.

Started in M8 (modpacks are the first place a whole archive of untrusted names is handled). Older helpers still
live where they were written: `fsutil.inside` (contained paths), `content_types.safe_filename`, `java.safe_extract`.
New archive, path and host work goes through here.
"""
from __future__ import annotations

import hashlib
import struct
import zipfile
from pathlib import Path, PurePosixPath
from typing import Iterable
from urllib.parse import urlsplit

from .errors import ValidationError

MAX_ARCHIVE_FILES = 20_000
MAX_ARCHIVE_BYTES = 2 * 1024 ** 3        # everything unpacked
MAX_MEMBER_BYTES = 512 * 1024 ** 2       # one file
MAX_RATIO = 1000                          # unpacked : packed, for members over 1 MiB (zip bombs)
MAX_PATH_LEN = 240
_RESERVED = {"con", "prn", "aux", "nul", *(f"com{i}" for i in range(1, 10)), *(f"lpt{i}" for i in range(1, 10))}
_BAD_CHARS = set('<>:"|?*') | {chr(i) for i in range(32)}
# Programs and scripts that run outside the game. Jars are counted separately (mods are jars); kubejs .js is game data.
EXECUTABLE_EXT = {".exe", ".dll", ".bat", ".cmd", ".com", ".scr", ".msi", ".ps1", ".vbs", ".sh", ".command",
                  ".app", ".so", ".dylib", ".lnk", ".py"}


def safe_relative(path: object) -> str:
    """A relative path from pack metadata, normalized to forward slashes, or ValidationError.

    Refuses traversal, absolute and drive paths, device names, characters Windows cannot store, and names that
    differ only by a trailing dot or space (they alias another file on Windows).
    """
    if not isinstance(path, str) or not path or len(path) > MAX_PATH_LEN or "\x00" in path:
        raise ValidationError("The pack contains an invalid file path")
    rel = path.replace("\\", "/")
    parts = rel.split("/")
    if rel.startswith("/") or ":" in parts[0] or any(p in ("", ".", "..") for p in parts):
        raise ValidationError(f"The pack contains an unsafe path: {path[:80]}")
    for p in parts:
        if (p != p.rstrip(" .") or any(c in _BAD_CHARS for c in p)
                or p.split(".")[0].lower() in _RESERVED or len(p) > 200):
            raise ValidationError(f"The pack contains an unusable file name: {path[:80]}")
    return "/".join(parts)


def host_in(url: object, hosts: Iterable[str]) -> bool:
    """HTTPS only, and the host (or a subdomain of it) must be on the list."""
    if not isinstance(url, str):
        return False
    try:
        parts = urlsplit(url)
    except ValueError:
        return False
    host = (parts.hostname or "").lower()
    return parts.scheme == "https" and any(host == h or host.endswith("." + h) for h in hosts)


def is_executable_name(name: str) -> bool:
    return PurePosixPath(name.lower()).suffix in EXECUTABLE_EXT


def check_zip(zf: zipfile.ZipFile, *, max_files: int = MAX_ARCHIVE_FILES, max_total: int = MAX_ARCHIVE_BYTES,
              max_member: int = MAX_MEMBER_BYTES, max_ratio: int = MAX_RATIO) -> list[zipfile.ZipInfo]:
    """Every file entry of an archive, after refusing hostile ones. Directories are dropped from the result.

    Checked: entry count, declared sizes (the real size is capped again while extracting), unsafe or duplicate
    names, symlinks and encrypted entries, and extreme compression ratios.
    """
    infos = zf.infolist()
    if len(infos) > max_files:
        raise ValidationError(f"The archive has too many files ({len(infos)})")
    files, seen, total = [], set(), 0
    for info in infos:
        if info.is_dir():
            safe_relative(info.filename.rstrip("/"))
            continue
        name = safe_relative(info.filename)
        if name.lower() in seen:
            raise ValidationError(f"The archive lists {name} twice")
        seen.add(name.lower())
        if info.flag_bits & 0x1:
            raise ValidationError("The archive is password protected")
        if (info.external_attr >> 16) & 0o170000 == 0o120000:
            raise ValidationError(f"The archive contains a link ({name}), which is not allowed")
        if info.file_size > max_member:
            raise ValidationError(f"{name} is too large")
        if info.file_size > 1024 * 1024 and info.file_size > max_ratio * max(1, info.compress_size):
            raise ValidationError(f"{name} is compressed suspiciously well, so it was not unpacked")
        total += info.file_size
        if total > max_total:
            raise ValidationError("The archive unpacks to too much data")
        files.append(info)
    return files


def read_member(zf: zipfile.ZipFile, name: str, limit: int) -> bytes:
    """One small member's bytes, never reading past `limit` whatever the header claims."""
    try:
        with zf.open(name) as f:
            data = f.read(limit + 1)
    except (KeyError, RuntimeError, zipfile.BadZipFile, NotImplementedError, OSError) as e:
        raise ValidationError(f"The archive has no readable {name}") from e
    if len(data) > limit:
        raise ValidationError(f"{name} is too large")
    return data


def extract_member(zf: zipfile.ZipFile, info: zipfile.ZipInfo, dest: Path, limit: int = MAX_MEMBER_BYTES) -> str:
    """Stream one member to `dest` (parent folders are made), refusing to write past `limit` real bytes.

    Returns the sha1 of what was written. The caller has already contained `dest` inside its own folder.
    """
    dest.parent.mkdir(parents=True, exist_ok=True)
    digest, written = hashlib.sha1(), 0
    try:
        with zf.open(info) as src, open(dest, "wb") as out:
            while chunk := src.read(1024 * 256):
                written += len(chunk)
                if written > limit:
                    raise ValidationError(f"{info.filename} is larger than it claims, so it was not unpacked")
                digest.update(chunk)
                out.write(chunk)
    except (zipfile.BadZipFile, RuntimeError, NotImplementedError, OSError) as e:
        dest.unlink(missing_ok=True)
        raise ValidationError(f"Could not unpack {info.filename}: {e}") from e
    except ValidationError:
        dest.unlink(missing_ok=True)
        raise
    return digest.hexdigest()


def hash_file(path: Path, algo: str = "sha1") -> str:
    digest = hashlib.new(algo)
    with open(path, "rb") as f:
        while chunk := f.read(1024 * 1024):
            digest.update(chunk)
    return digest.hexdigest()


def safe_join(root: Path, relative: object) -> Path:
    """`relative` (from metadata or the UI) joined under `root`; refuses traversal and any link that leaves root."""
    path = root.joinpath(*safe_relative(relative).split("/"))
    try:
        inside = path.resolve().is_relative_to(root.resolve())
    except (OSError, RuntimeError):
        inside = False
    if not inside:
        raise ValidationError(f"That path leaves its folder: {str(relative)[:80]}")
    return path


MAX_JAR_ENTRIES = 50_000          # a real mod jar stays far below this; the zip format itself stops at 65,535
MAX_JAR_DIRECTORY = 16 * 1024 ** 2
MAX_JAR_BYTES = 1024 ** 3


def open_jar(path: Path) -> zipfile.ZipFile:
    """Open an untrusted .jar for reading members, after checking its table of contents is a sane size.

    Python reads a zip's whole central directory into memory when opening it, so a file that claims millions of
    entries is refused here, from the few bytes at its end, before that happens. Nothing is extracted.
    """
    try:
        size = path.stat().st_size
        if size > MAX_JAR_BYTES:
            raise ValidationError("The file is too large to be a mod")
        with open(path, "rb") as f:
            f.seek(max(0, size - 65_557))
            tail = f.read()
    except OSError as e:
        raise ValidationError(f"Could not read the file: {e}") from e
    at = tail.rfind(b"PK\x05\x06")
    if at < 0 or len(tail) - at < 22:
        raise ValidationError("This file is not a readable .jar")
    entries, directory = struct.unpack_from("<HI", tail, at + 10)
    if entries == 0xFFFF or directory == 0xFFFFFFFF or entries > MAX_JAR_ENTRIES or directory > MAX_JAR_DIRECTORY:
        raise ValidationError("The file lists too many entries to be a mod")
    try:
        return zipfile.ZipFile(path)
    except (zipfile.BadZipFile, OSError) as e:
        raise ValidationError("This file is not a readable .jar") from e


# JVM arguments that run code, open the game to the network or change what the game is built from. A pack that
# ships one of these must be seen and confirmed (level "red": launch needs a confirm; "amber": a warning).
_JVM_RISKS: tuple[tuple[str, str, str], ...] = (
    ("-javaagent:", "loads an agent that can rewrite any code in the game", "red"),
    ("-agentpath:", "loads native code into the game", "red"),
    ("-agentlib:", "loads an agent library (often used for remote debugging)", "red"),
    ("-xbootclasspath", "replaces core Java classes", "red"),
    ("-xx:onerror=", "runs a program when the game crashes", "red"),
    ("-xx:onoutofmemoryerror=", "runs a program when the game runs out of memory", "red"),
    ("-xx:vmoptionsfile", "reads more options from a file that is not shown here", "amber"),
    ("-xx:flags=", "reads more options from a file that is not shown here", "amber"),
    ("-djava.security.manager", "changes the Java security rules", "red"),
    ("-djava.security.policy", "changes the Java security rules", "red"),
    ("-dlog4j.configurationfile=http", "downloads its logging setup from a web address", "red"),
    ("-dlog4j2.configurationfile=http", "downloads its logging setup from a web address", "red"),
    ("-dlog4j2.formatmsglookups=true", "turns on message lookups (the Log4Shell weakness)", "red"),
    ("-dlog4j2.formatmsgnolookups=false", "turns on message lookups (the Log4Shell weakness)", "red"),
    ("-dcom.sun.jndi", "changes how remote names are looked up", "red"),
    ("-dcom.sun.management.jmxremote", "opens the game to remote management", "amber"),
    ("-xrunjdwp", "opens a remote debugging port", "amber"),
    ("-xdebug", "turns on remote debugging", "amber"),
    ("@", "reads more options from a file that is not shown here", "amber"),
)


def risky_jvm_args(args: Iterable[str]) -> list[dict]:
    """[{arg, reason, level}] for JVM arguments that need a person's confirmation. Matching ignores case."""
    out = []
    for arg in args:
        low = arg.lower()
        for prefix, reason, level in _JVM_RISKS:
            if low.startswith(prefix):
                out.append({"arg": arg[:80], "reason": reason, "level": level})
                break
    return out
