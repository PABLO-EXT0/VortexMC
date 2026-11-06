"""Safety checks for data that arrives from outside: archives, paths from pack metadata, hosts.

Every archive, path, host, hash and redaction check lives here, except two thin helpers that predate this file:
`fsutil.inside` (contained paths from version metadata) and `content_types.safe_filename`.
"""
from __future__ import annotations

import getpass
import hashlib
import logging
import re
import struct
import tarfile
import threading
import zipfile
from pathlib import Path, PurePosixPath
from typing import Iterable
from urllib.parse import urlsplit

from .errors import ValidationError
from .longpath import long_path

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


_HOST_LABEL = re.compile(r"[a-z0-9](?:[a-z0-9-]{0,61}[a-z0-9])?(?:\.[a-z0-9](?:[a-z0-9-]{0,61}[a-z0-9])?)+")


def external_host(url: str) -> str:
    """The host of an https address a person may open in their browser, or ValidationError (no other scheme, no login
    inside the address, no look-alike letters from other alphabets, which is how fake sites hide)."""
    try:
        parts = urlsplit(url)
        host = (parts.hostname or "").lower()
    except ValueError as e:
        raise ValidationError("That is not a valid web address") from e
    labels = host.split(".")
    plain = bool(_HOST_LABEL.fullmatch(host)) and len(labels) >= 2 and not labels[-1].isdigit() and not any(l.startswith("xn--") for l in labels)
    if parts.scheme != "https" or not host or "@" in parts.netloc or not plain:   # also no IP addresses, no punycode look-alikes
        raise ValidationError("Only plain https addresses can be opened from here")
    return host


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


MAX_RUNTIME_FILES = 50_000                 # a Java or Horizon archive, already hash-checked but still capped
MAX_RUNTIME_BYTES = 6 * 1024 ** 3
MAX_RUNTIME_MEMBER = 2 * 1024 ** 3


def _tar_members(t: tarfile.TarFile, root: Path) -> list[tarfile.TarInfo]:
    """Every entry, after refusing names or links that leave `root`, device files and oversized content."""
    members, total = [], 0
    for m in t:
        if len(members) >= MAX_RUNTIME_FILES:
            raise ValidationError("The archive has too many files")
        target = (root / m.name).resolve()
        if not target.is_relative_to(root) or not (m.isreg() or m.isdir() or m.issym() or m.islnk()):
            raise ValidationError(f"The archive holds an unsafe entry: {m.name[:80]}")
        if m.issym() or m.islnk():
            base = root if m.islnk() else target.parent
            if PurePosixPath(m.linkname).is_absolute() or not (base / m.linkname).resolve().is_relative_to(root):
                raise ValidationError(f"The archive holds a link that leaves its folder: {m.name[:80]}")
        total += m.size
        if m.size > MAX_RUNTIME_MEMBER or total > MAX_RUNTIME_BYTES:
            raise ValidationError("The archive unpacks to too much data")
        members.append(m)
    return members


def safe_extract(archive: Path, dest: Path) -> None:
    """Unpack a .zip or .tar.* into `dest`: traversal, escaping links, device files and bombs are refused first."""
    root = long_path(dest.resolve())
    try:
        if archive.name.endswith(".zip"):
            with zipfile.ZipFile(archive) as z:
                for info in check_zip(z, max_files=MAX_RUNTIME_FILES, max_total=MAX_RUNTIME_BYTES, max_member=MAX_RUNTIME_MEMBER):
                    extract_member(z, info, safe_join(root, info.filename), limit=MAX_RUNTIME_MEMBER)
        else:
            with tarfile.open(archive) as t:
                members = _tar_members(t, root)
                t.extractall(root, members=members, **({"filter": "data"} if hasattr(tarfile, "data_filter") else {}))  # noqa: S202
    except (OSError, EOFError, zipfile.BadZipFile, tarfile.TarError) as e:
        raise ValidationError(f"Could not unpack {archive.name}: {e}") from e


def clean_file_name(name: object, fallback: str = "file") -> str:
    """A name that is safe in any archive or folder: no paths, no controls, no leading dots."""
    last = str(name).replace("\\", "/").rsplit("/", 1)[-1]
    clean = re.sub(r"[^A-Za-z0-9._ ()+-]", "_", last).strip(" .")[:120]
    return clean or fallback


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


# --- redaction ---------------------------------------------------------------------------------------------------
# Everything that leaves the machine's own log files (diagnostics, exports, crash notes) and everything written to
# the launcher log passes through `redact_text`. It removes tokens, keys, e-mail addresses, user names inside paths
# and the names registered with `register_secret` / given as `extra`. It cannot know every secret: it is a net, not
# a licence to log them. Tokens are kept out of log calls in the first place.
REDACTED = "<redacted>"
_KEY_NAMES = (r"access[_-]?token|refresh[_-]?token|id[_-]?token|device[_-]?code|identity[_-]?token|client[_-]?secret|api[_-]?key|"
              r"x-api-key|authorization|password|passwd|secret|session[_-]?id|xuid|sessionid|bearer|rpsticket|xtoken")
_PATTERNS: tuple[tuple[re.Pattern, str], ...] = (
    (re.compile(r"(?i)(\b(?:" + _KEY_NAMES + r")\b[\"']?\s*[:=]\s*[\"']?)(?:bearer\s+)?[^\s\"',&;}]{6,}"), r"\1" + REDACTED),
    (re.compile(r"(--(?:accessToken|session|xuid|clientId|userProperties|uuid|username)[\s,=]+)[^\s,\]]+"), r"\1" + REDACTED),
    (re.compile(r"(?i)\bbearer\s+[A-Za-z0-9._~+/=\-]{8,}"), "Bearer " + REDACTED),
    (re.compile(r"\beyJ[A-Za-z0-9_\-]{8,}(?:\.[A-Za-z0-9_\-]*){2,4}"), REDACTED),    # JWT, and the 5-part JWE Xbox uses
    (re.compile(r"\bXBL3\.0 x=[^\s\"']+"), REDACTED),
    (re.compile(r"(?<![A-Za-z0-9._\-])M\.[A-Z][A-Z0-9_]*\.[^\s\"'<>]{16,}"), REDACTED),   # Microsoft consumer refresh token
    (re.compile(r"(?<![A-Za-z0-9+/_\-])(?:d=)?Ew[A-Za-z0-9+/_\-]{40,}={0,2}"), REDACTED),   # Microsoft consumer access token
    (re.compile(r"(?i)([?&](?:key|token|access_token|api_key|code|secret|signature|sig)=)[^&\s\"']+"), r"\1" + REDACTED),
    (re.compile(r"(?i)(https?://)[^/\s:@]+:[^/\s@]+@"), r"\1" + REDACTED + "@"),
    (re.compile(r"(Setting user:\s*)\S+"), r"\1<player>"),
    (re.compile(r"[A-Za-z0-9._%+\-]{1,64}@[A-Za-z0-9\-]{1,63}(?:\.[A-Za-z0-9\-]{1,63})+"), "<email>"),
    (re.compile(r"(?i)([A-Z]:[\\/]+Users[\\/]+)[^\\/\s\"'<>|]+"), r"\1<user>"),
    (re.compile(r"(/home/|/Users/)[^/\s\"'<>|]+"), r"\1<user>"),
)
_LONG_TOKEN = re.compile(r"(?<![A-Za-z0-9_\-])[A-Za-z0-9_\-]{60,}(?![A-Za-z0-9_\-])")
_MAX_SECRETS = 64
_secrets: list[str] = []
_secrets_lock = threading.Lock()


def register_secret(value: object) -> None:
    """Remember a secret (a token) so it is masked wherever it shows up in text. Short values are ignored."""
    if isinstance(value, str) and len(value) >= 8:
        with _secrets_lock:
            if value not in _secrets:
                _secrets.append(value)
                del _secrets[:-_MAX_SECRETS]


def forget_secrets() -> None:
    with _secrets_lock:
        _secrets.clear()


def _not_hash(m: re.Match) -> str:
    text = m.group(0)
    return text if re.fullmatch(r"[0-9a-fA-F]+", text) else REDACTED   # sha1/sha256/sha512 are not secrets


def redact_counted(text: str, extra: Iterable[str] = ()) -> tuple[str, int]:
    """(redacted text, how many things were masked)."""
    if not isinstance(text, str) or not text:
        return (text if isinstance(text, str) else ""), 0
    count = 0
    with _secrets_lock:
        known = list(_secrets)
    for value in (*known, *extra):
        if isinstance(value, str) and len(value) >= 3 and value in text:
            count += text.count(value)
            text = text.replace(value, "<player>" if value in extra else REDACTED)
    for pattern, repl in _PATTERNS:
        text, n = pattern.subn(repl, text)
        count += n
    text, n = _LONG_TOKEN.subn(_not_hash, text)
    count += n
    try:
        user = getpass.getuser()
    except Exception:   # no passwd entry in some containers
        user = ""
    if len(user) >= 4 and user.lower() not in {"user", "root", "admin", "runner", "claude"}:
        text, n = re.subn(rf"(?<![A-Za-z0-9]){re.escape(user)}(?![A-Za-z0-9])", "<user>", text)
        count += n
    return text, count


def redact_text(text: str, extra: Iterable[str] = ()) -> str:
    return redact_counted(text, extra)[0]


class RedactingFormatter(logging.Formatter):
    """A log formatter whose whole output (message and traceback) is redacted before any handler writes it."""

    def format(self, record: logging.LogRecord) -> str:
        try:
            return redact_text(super().format(record))
        except Exception:   # logging must never raise
            return REDACTED


# --- the page's content security policy ----------------------------------------------------------------------------
# Scripts and styles only from the launcher's own files; no inline code, no plug-ins, no frames, no forms, no network
# from the page except its own server (the Python side makes every download). Images may also come from the two
# content CDNs because project icons are shown in Discover.
# 'unsafe-eval' is pywebview's: its api.js builds the bridge with new Function, and Window.evaluate_js wraps every call
# from Python in eval, so without it the bridge is empty and no reply reaches the page. Our own code never evals
# (test_ui_code_never_evals), and with no inline or remote script an attacker has no way to reach it.
CSP = ("default-src 'none'; script-src 'self' 'unsafe-eval'; style-src 'self'; font-src 'self'; connect-src 'self'; "
       "img-src 'self' data: blob: https://cdn.modrinth.com https://media.forgecdn.net https://*.forgecdn.net https://horizon-rust.github.io; "
       "media-src 'self' blob:; worker-src 'self' blob:; object-src 'none'; base-uri 'none'; form-action 'none'; "
       "frame-ancestors 'none'")
