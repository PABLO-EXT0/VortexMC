"""Reading Horizon mod files. Nothing here runs anything, and nothing is unpacked until a file has passed.

Rules are Horizon's docs/api/mod-files.md and api/mod-index.md, enforced on our own reading of the zip. An
.hnmod is untrusted input: every path, size, entry type and manifest field is checked before a byte is used.
"""
from __future__ import annotations

import io
import json
import re
import stat
import tomllib
import zipfile
from dataclasses import dataclass, field
from pathlib import Path, PurePosixPath

from ..core.errors import ValidationError
from ..core.security import extract_member, hash_file, safe_join

MANIFEST = "horizon-native.json"
MIXIN = "horizon-mixin.toml"
CONTENT = "horizon-mod.toml"
PACK = "horizon-modpack.toml"
SHADER = "horizon-shaders.toml"
ID = re.compile(r"^[a-z0-9_]{1,64}\Z")
REVISION = re.compile(r"^[0-9a-f]{40}\Z")
MAX_FILE = 64 * 1024 ** 2             # a registry file, and a native bundle unpacked
MAX_NATIVE_ENTRIES = 512
MAX_TOML = 1024 ** 2
MAX_CONTENT_FILES = 65_536
MAX_CONTENT_ENTRY = 16 * 1024 ** 2
MAX_CONTENT_TOTAL = 512 * 1024 ** 2
MAX_RATIO = 500                       # deflate tops out near 1032:1; real text is under 20:1
TEXT_NAMES = ("README", "LICENSE", "LICENCE", "COPYING", "NOTICE")
UNSUPPORTED_TABLES = {"api": "a trait mod ([api])", "dependencies": "mod dependencies ([dependencies])",
                      "post_build": "a post-build step ([[post_build]])"}
KINDS = {".hmod": "content", ".hnmod": "native", ".hpack": "pack", ".hshader": "shader"}


class BadBundle(ValidationError):
    code = "bad_mod_file"


@dataclass(frozen=True)
class Native:
    id: str
    version: str
    game: str
    horizon: str
    mixins: str
    hooks: int | None
    crates: bool = False
    unsupported: tuple[str, ...] = ()


@dataclass
class Info:
    kind: str                    # content | native | pack | shader
    id: str
    name: str
    version: str
    sha256: str
    size: int
    native: Native | None = None
    manifest: dict = field(default_factory=dict)


def _check_path(name: str) -> None:
    if not name or name.startswith("/") or "\\" in name or ":" in name or any(ord(c) < 32 for c in name):
        raise BadBundle(f"The file holds an unsafe path: {name[:80]!r}")
    if any(p in ("", ".", "..") for p in name.split("/")):
        raise BadBundle(f"The file holds an unsafe path: {name[:80]!r}")


def _entries(zf: zipfile.ZipFile, *, max_files: int, max_entry: int, max_total: int) -> list[zipfile.ZipInfo]:
    """Every file entry, after refusing what mod-files.md refuses and anything that lies about its size."""
    infos, seen, total = [], set(), 0
    for info in zf.infolist():
        name = info.filename
        if info.is_dir():
            _check_path(name.rstrip("/"))
            continue
        _check_path(name)
        mode = info.external_attr >> 16
        if info.create_system == 3 and stat.S_IFMT(mode) not in (0, stat.S_IFREG):
            raise BadBundle(f"The file holds a link or device: {name[:80]}")
        if info.compress_type not in (zipfile.ZIP_STORED, zipfile.ZIP_DEFLATED):
            raise BadBundle(f"The file uses a compression method Horizon does not read: {name[:80]}")
        if info.flag_bits & 0x1:
            raise BadBundle("Encrypted mod files are refused")
        if name in seen or name.casefold() in seen:
            raise BadBundle(f"The file lists a path twice: {name[:80]}")
        seen |= {name, name.casefold()}
        total += info.file_size
        if len(infos) >= max_files:
            raise BadBundle("The file holds too many entries")
        if info.file_size > max_entry or total > max_total:
            raise BadBundle("The file unpacks to too much data")
        if info.compress_size and info.file_size / info.compress_size > MAX_RATIO and info.file_size > 1024 ** 2:
            raise BadBundle("The file looks like a zip bomb")
        infos.append(info)
    return infos


def _read(zf: zipfile.ZipFile, info: zipfile.ZipInfo, limit: int) -> bytes:
    with zf.open(info) as f:
        data = f.read(limit + 1)
    if len(data) > limit:
        raise BadBundle(f"{info.filename[:80]} is too big")
    return data


def _toml(raw: bytes, name: str) -> dict:
    try:
        return tomllib.loads(raw.decode("utf-8"))
    except (ValueError, UnicodeDecodeError) as e:
        raise BadBundle(f"{name} is not valid: {e}") from e


def _allowed(rest: str) -> bool:
    """mod-files.md: under mixins/<id>/ only sources, data folders and a crate folder's text files."""
    parts = rest.split("/")
    if rest.endswith((".rs", ".toml")):
        return True
    if len(parts) >= 2 and (parts[0] == "data" or (len(parts) >= 3 and parts[1] == "data")):
        return True
    return len(parts) <= 2 and (parts[-1].startswith(TEXT_NAMES) or parts[-1] == ".gitignore")


def _read_native(zf: zipfile.ZipFile, infos: list[zipfile.ZipInfo]) -> Native:
    by_name = {i.filename: i for i in infos}
    if MANIFEST not in by_name:
        raise BadBundle(f"This is not a native mod: it has no {MANIFEST}")
    try:
        data = json.loads(_read(zf, by_name[MANIFEST], MAX_TOML))
    except (ValueError, UnicodeDecodeError) as e:
        raise BadBundle(f"{MANIFEST} is not valid JSON") from e
    if not isinstance(data, dict) or set(data) - {"schema", "id", "version", "game", "horizon", "mixins", "hooks"}:
        raise BadBundle(f"{MANIFEST} has fields Horizon does not know")
    mod_id, version, game = data.get("id"), data.get("version"), data.get("game")
    horizon, mixins, hooks = data.get("horizon"), data.get("mixins"), data.get("hooks")
    if data.get("schema") != 1 or not isinstance(mod_id, str) or not ID.match(mod_id):
        raise BadBundle(f"{MANIFEST} has no valid schema and id")
    if not (isinstance(version, str) and version and len(version) <= 64 and isinstance(game, str) and game and len(game) <= 16):
        raise BadBundle(f"{MANIFEST} has no valid version and game")
    if not (isinstance(horizon, str) and REVISION.match(horizon) and isinstance(mixins, str) and REVISION.match(mixins)):
        raise BadBundle(f"{MANIFEST} must pin exact Horizon and horizon-mixins commits")
    if hooks is not None and (isinstance(hooks, bool) or not isinstance(hooks, int) or hooks < 1):
        raise BadBundle(f"{MANIFEST} has an invalid hooks version")
    prefix = f"mixins/{mod_id}/"
    for name in by_name:
        if name != MANIFEST and (not name.startswith(prefix) or not _allowed(name[len(prefix):])):
            raise BadBundle(f"The mod holds an unexpected file: {name[:80]}")
    mixin_name = f"{prefix}{MIXIN}"
    if mixin_name not in by_name:
        raise BadBundle(f"The mod has no {MIXIN}")
    mixin = _toml(_read(zf, by_name[mixin_name], MAX_TOML), MIXIN)
    head, compat = mixin.get("mod"), mixin.get("compatibility")
    if not isinstance(head, dict) or head.get("id") != mod_id or head.get("version") != version:
        raise BadBundle(f"{MIXIN} and {MANIFEST} name different mods")
    if not isinstance(compat, dict) or compat.get("horizon_revision") != horizon:
        raise BadBundle(f"{MIXIN} and {MANIFEST} pin different Horizon commits")
    unsupported = tuple(text for key, text in UNSUPPORTED_TABLES.items() if key in mixin)
    return Native(mod_id, version, game, horizon, mixins, hooks, crates="crate" in mixin, unsupported=unsupported)


def _name(table: dict, fallback: str) -> str:
    name = table.get("name")
    return name[:120] if isinstance(name, str) and name else fallback


def read_file(path: Path) -> Info:
    """What a mod file is. Refuses anything that is not exactly what its extension promises."""
    kind = KINDS.get(path.suffix.lower())
    if kind is None:
        raise BadBundle("VortexMC reads .hmod, .hnmod, .hpack and .hshader files")
    try:
        size = path.stat().st_size
    except OSError as e:
        raise BadBundle(f"Could not read {path.name}: {e}") from e
    if size > MAX_FILE:
        raise BadBundle("Mod files can be 64 MiB at most")
    sha256 = hash_file(path, "sha256")
    try:
        with zipfile.ZipFile(path) as zf:
            if kind == "native":
                infos = _entries(zf, max_files=MAX_NATIVE_ENTRIES, max_entry=MAX_FILE, max_total=MAX_FILE)
                native = _read_native(zf, infos)
                return Info(kind, native.id, native.id, native.version, sha256, size, native=native)
            infos = _entries(zf, max_files=MAX_CONTENT_FILES, max_entry=MAX_CONTENT_ENTRY, max_total=MAX_CONTENT_TOTAL)
            names = {i.filename: i for i in infos}
            if MANIFEST in names:
                raise BadBundle("A .hmod with native code is not supported yet. Use the mod's .hnmod file.")
            if kind == "content":
                return _content(zf, names, sha256, size)
            if kind == "pack":
                return _pack(zf, names, sha256, size)
            return _shader(zf, names, sha256, size)
    except zipfile.BadZipFile as e:
        raise BadBundle(f"{path.name} is not a readable mod file") from e
    except OSError as e:
        raise BadBundle(f"Could not read {path.name}: {e}") from e


def _manifest(zf: zipfile.ZipFile, names: dict, name: str) -> dict:
    if name not in names:
        raise BadBundle(f"The file has no {name}")
    return _toml(_read(zf, names[name], MAX_TOML), name)


def _id(data: dict, name: str) -> tuple[str, str]:
    mod_id, version = data.get("id"), data.get("version")
    if not isinstance(mod_id, str) or not ID.match(mod_id) or not isinstance(version, str) or not version:
        raise BadBundle(f"{name} has no valid id and version")
    return mod_id, version[:64]


def _content(zf: zipfile.ZipFile, names: dict, sha256: str, size: int) -> Info:
    data = _manifest(zf, names, CONTENT)
    mod_id, version = _id(data, CONTENT)
    for name in names:
        top = name.split("/")[0]
        if name != CONTENT and top not in ("assets", "data"):
            raise BadBundle(f"The mod holds an unexpected file: {name[:80]}")
    return Info("content", mod_id, _name(data, mod_id), version, sha256, size, manifest=data)


def _shader(zf: zipfile.ZipFile, names: dict, sha256: str, size: int) -> Info:
    data = _manifest(zf, names, SHADER)
    mod_id, version = _id(data, SHADER)
    return Info("shader", mod_id, _name(data, mod_id), version, sha256, size, manifest=data)


PACK_FILES = ("options.txt", "horizon-graphics.txt", "horizon-extras.txt")


def override_allowed(rest: str, mod_ids: set[str]) -> bool:
    """api/mod-index.md: the only things an .hpack's overrides/ may hold."""
    parts = rest.split("/")
    if rest in PACK_FILES or (len(parts) == 2 and parts[0] == "resourcepacks" and parts[1].endswith(".zip")):
        return True
    return len(parts) >= 4 and parts[:2] == ["horizon-mods", ".horizon-mod-data"] and parts[2] in mod_ids


def _pack(zf: zipfile.ZipFile, names: dict, sha256: str, size: int) -> Info:
    data = _manifest(zf, names, PACK)
    if data.get("format") != 1:
        raise BadBundle("This pack needs a newer VortexMC")
    pack_id, version = _id(data, PACK)
    mods = data.get("mods", [])
    if not isinstance(mods, list) or len(mods) > 500:
        raise BadBundle(f"{PACK} has no valid mod list")
    for m in mods:
        if not (isinstance(m, dict) and isinstance(m.get("id"), str) and ID.match(m["id"]) and isinstance(m.get("version"), str)
                and isinstance(m.get("sha256"), str) and re.fullmatch(r"[0-9a-f]{64}", m["sha256"])):
            raise BadBundle(f"{PACK} lists a mod without an id, version and sha256")
    ids = {m["id"] for m in mods}
    total = 0
    for name, info in names.items():
        if name == PACK:
            continue
        if not name.startswith("overrides/") or not override_allowed(name[len("overrides/"):], ids):
            raise BadBundle(f"The pack holds a file it may not: {name[:80]}")
        total += info.file_size
        if info.file_size > MAX_FILE or total > 256 * 1024 ** 2:
            raise BadBundle("The pack's overrides are too big")
    return Info("pack", pack_id, _name(data, pack_id), version, sha256, size, manifest=data)


def unpack_native(path: Path, dest: Path) -> Native:
    """Writes one checked bundle's sources to `dest` (dest/mixins/<id>/...), re-reading the file so what is compiled
    is what was checked, never a stale copy."""
    info = read_file(path)
    if info.native is None:
        raise BadBundle("This is not a native mod")
    prefix = f"mixins/{info.id}/"
    with zipfile.ZipFile(path) as zf:
        for entry in _entries(zf, max_files=MAX_NATIVE_ENTRIES, max_entry=MAX_FILE, max_total=MAX_FILE):
            if entry.filename.startswith(prefix):
                target = safe_join(dest, entry.filename)
                target.parent.mkdir(parents=True, exist_ok=True)
                extract_member(zf, entry, target, limit=MAX_FILE)
    return info.native


def extract_override(zf: zipfile.ZipFile, name: str, game_dir: Path) -> None:
    rest = name[len("overrides/"):]
    target = safe_join(game_dir, rest)
    target.parent.mkdir(parents=True, exist_ok=True)
    extract_member(zf, zf.getinfo(name), target, limit=MAX_FILE)


def pack_folder(folder: Path, out: Path, default_mixins: str) -> Info:
    """A bundle folder (an unpacked .hnmod, or a source folder with horizon-mixin.toml) as a checked .hnmod."""
    root = folder.resolve()
    files = []
    for p in sorted(root.rglob("*")):
        if p.is_symlink():
            raise BadBundle(f"The folder holds a link: {p.name[:80]}")
        if p.is_file():
            files.append(p)
    if len(files) > MAX_NATIVE_ENTRIES or sum(p.stat().st_size for p in files) > MAX_FILE:
        raise BadBundle("The folder is too big to be a native mod")
    names = {p.relative_to(root).as_posix(): p for p in files}
    if MANIFEST not in names and MIXIN in names:
        names = _from_source(root, names, default_mixins)
    if MANIFEST not in names:
        raise BadBundle(f"The folder has no {MANIFEST} or {MIXIN}")
    buffer = io.BytesIO()
    with zipfile.ZipFile(buffer, "w", zipfile.ZIP_DEFLATED) as zf:
        for name in sorted(names):
            source = names[name]
            info = zipfile.ZipInfo(str(PurePosixPath(name)), date_time=(1980, 1, 1, 0, 0, 0))
            info.compress_type = zipfile.ZIP_DEFLATED
            info.external_attr = 0o100644 << 16
            zf.writestr(info, source if isinstance(source, bytes) else source.read_bytes())
    out.write_bytes(buffer.getvalue())
    return read_file(out)


def _from_source(root: Path, names: dict, default_mixins: str) -> dict:
    data = _toml((root / MIXIN).read_bytes(), MIXIN)
    head, compat = data.get("mod") or {}, data.get("compatibility") or {}
    revision = compat.get("horizon_revision") if isinstance(compat, dict) else None
    if not isinstance(revision, str) or not REVISION.match(revision):
        raise BadBundle(f"{MIXIN} must pin a Horizon commit ([compatibility] horizon_revision)")
    mod_id, version = head.get("id"), head.get("version")
    if not isinstance(mod_id, str) or not ID.match(mod_id) or not isinstance(version, str) or not version:
        raise BadBundle(f"{MIXIN} has no valid [mod] id and version")
    packed: dict = {f"mixins/{mod_id}/{name}": path for name, path in names.items()}
    packed[MANIFEST] = json.dumps({"schema": 1, "id": mod_id, "version": version, "game": "26.3", "horizon": revision,
                                   "mixins": default_mixins}).encode("utf-8")
    return packed


def hooks_needed(mods: list[Native]) -> int:
    return max((m.hooks or 0 for m in mods), default=0)
