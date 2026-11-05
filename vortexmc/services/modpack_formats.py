"""Reading modpack archives: Modrinth `.mrpack` and CurseForge zips. Pure parsing, nothing is written anywhere.

Checked against docs.modrinth.com/modpacks/format (Nov 2026) and the CurseForge manifest layout
(`manifest.json`: minecraft.version, minecraft.modLoaders[{id: "<loader>-<version>", primary}], files[{projectID,
fileID, required}], overrides). Everything in an archive is untrusted: names, paths, URLs, sizes, versions.

A parsed pack is plain data:
  {format, name, version, summary, author, mc_version, loader, loader_version, notes[],
   files[{path, urls, sha1, sha512, size, client, server}]      (mrpack: direct downloads)
   cf_files[{project_id, file_id, required}]                     (curseforge: resolved through the API later)
   overrides[{member, path, size, side}]                         (files shipped inside the archive)}
"""
from __future__ import annotations

import json
import re
import zipfile
from pathlib import Path
from typing import Any

from ..core.errors import ValidationError
from ..core.security import MAX_ARCHIVE_FILES, check_zip, host_in, read_member, safe_relative
from .loader_meta import LOADERS

INDEX_LIMIT = 16 * 1024 * 1024
MAX_PACK_FILES = 5000
MR_HOSTS = ("cdn.modrinth.com", "github.com", "raw.githubusercontent.com", "gitlab.com")   # the format's own list
CF_HOSTS = ("forgecdn.net", "curseforge.com")
MR_KEYS = {"fabric-loader": "fabric", "quilt-loader": "quilt", "forge": "forge", "neoforge": "neoforge"}
SIDES = ("required", "optional", "unsupported")
SHA1, SHA512 = re.compile(r"^[0-9a-f]{40}\Z"), re.compile(r"^[0-9a-f]{128}\Z")
SAFE_VERSION = re.compile(r"^[A-Za-z0-9][A-Za-z0-9._+-]{0,63}\Z")
RESERVED_TOP = ".vortex"   # VortexMC's own folder inside the game directory


def game_path(path: Any) -> str:
    """A path inside the game directory taken from a pack."""
    rel = safe_relative(path)
    if rel.split("/")[0].lower() == RESERVED_TOP:
        raise ValidationError(f"The pack tries to write into VortexMC's own folder: {rel[:60]}")
    return rel


def _text(value: Any, default: str = "", limit: int = 120) -> str:
    return value.strip()[:limit] if isinstance(value, str) else default


def _json(zf: zipfile.ZipFile, name: str) -> dict:
    try:
        data = json.loads(read_member(zf, name, INDEX_LIMIT).decode("utf-8"))
    except (ValueError, UnicodeDecodeError) as e:
        raise ValidationError(f"{name} is not valid JSON") from e
    if not isinstance(data, dict):
        raise ValidationError(f"{name} is not a modpack description")
    return data


def _overrides(infos: list[zipfile.ZipInfo], layers: list[tuple[str, str]]) -> list[dict]:
    """Archive files that ship inside the pack. Later layers (client overrides) replace earlier ones."""
    out: dict[str, dict] = {}
    for prefix, side in layers:
        for info in infos:
            if info.filename.startswith(prefix + "/"):
                rel = game_path(info.filename[len(prefix) + 1:])
                out[rel.lower()] = {"member": info.filename, "path": rel, "size": info.file_size, "side": side}
    return sorted(out.values(), key=lambda o: o["path"])


# --- Modrinth ---
def _mr_loader(deps: Any) -> tuple[str, str, list[str]]:
    if not isinstance(deps, dict) or not isinstance(deps.get("minecraft"), str):
        raise ValidationError("The pack does not say which Minecraft version it needs")
    found = [(MR_KEYS[k], v) for k, v in deps.items() if k in MR_KEYS]
    if len(found) > 1:
        raise ValidationError("The pack asks for more than one mod loader")
    notes = [f"Unknown requirement ignored: {k}" for k in deps if k != "minecraft" and k not in MR_KEYS][:3]
    loader, version = found[0] if found else ("", "")
    if loader and not (isinstance(version, str) and SAFE_VERSION.match(version)):
        raise ValidationError("The pack names an invalid loader version")
    return loader, version, notes


def _mr_file(raw: Any, seen: set[str]) -> dict:
    if not isinstance(raw, dict):
        raise ValidationError("The pack lists a file in a form VortexMC does not understand")
    path = game_path(raw.get("path"))
    if path.lower() in seen:
        raise ValidationError(f"The pack lists {path} twice")
    seen.add(path.lower())
    hashes = raw.get("hashes") if isinstance(raw.get("hashes"), dict) else {}
    sha1, sha512 = str(hashes.get("sha1", "")).lower(), str(hashes.get("sha512", "")).lower()
    if not SHA1.match(sha1) or (sha512 and not SHA512.match(sha512)):
        raise ValidationError(f"{path} has no valid checksum, so it cannot be verified")
    urls = [u for u in raw.get("downloads", []) if isinstance(u, str)] if isinstance(raw.get("downloads"), list) else []
    if not urls:
        raise ValidationError(f"{path} has no download link")
    size = raw.get("fileSize")
    env = raw.get("env") if isinstance(raw.get("env"), dict) else {}
    side = {s: env.get(s) if env.get(s) in SIDES else "required" for s in ("client", "server")}
    return {"path": path, "urls": urls[:8], "sha1": sha1, "sha512": sha512, "client": side["client"], "server": side["server"],
            "size": size if isinstance(size, int) and not isinstance(size, bool) and 0 <= size < 2 ** 40 else None}


def _read_mrpack(zf: zipfile.ZipFile, infos: list[zipfile.ZipInfo]) -> dict:
    index = _json(zf, "modrinth.index.json")
    if index.get("formatVersion") != 1 or index.get("game") != "minecraft":
        raise ValidationError("This modpack uses a format version VortexMC does not support")
    loader, loader_version, notes = _mr_loader(index.get("dependencies"))
    raw_files = index.get("files")
    if not isinstance(raw_files, list) or len(raw_files) > MAX_PACK_FILES:
        raise ValidationError("The pack lists too many files, or none in a readable form")
    seen: set[str] = set()
    return {"format": "mrpack", "name": _text(index.get("name"), "Modpack", 64), "version": _text(index.get("versionId"), "", 64),
            "summary": _text(index.get("summary"), "", 300), "author": "", "mc_version": index["dependencies"]["minecraft"],
            "loader": loader, "loader_version": loader_version, "notes": notes,
            "files": [_mr_file(f, seen) for f in raw_files], "cf_files": [],
            "overrides": _overrides(infos, [("overrides", "all"), ("client-overrides", "client")])}


# --- CurseForge ---
def _cf_loader(manifest: dict) -> tuple[str, str]:
    mc = manifest.get("minecraft")
    loaders = mc.get("modLoaders") if isinstance(mc, dict) else None
    if not isinstance(mc, dict) or not isinstance(mc.get("version"), str):
        raise ValidationError("The pack does not say which Minecraft version it needs")
    if not loaders:
        return "", ""
    pick = next((m for m in loaders if isinstance(m, dict) and m.get("primary")), loaders[0])
    ident = pick.get("id") if isinstance(pick, dict) else None
    name, _, version = (ident or "").partition("-")
    if name not in LOADERS or not SAFE_VERSION.match(version):
        raise ValidationError(f"The pack needs a mod loader VortexMC does not support ({str(ident)[:40]})")
    return name, version


def _read_curseforge(zf: zipfile.ZipFile, infos: list[zipfile.ZipInfo]) -> dict:
    manifest = _json(zf, "manifest.json")
    if manifest.get("manifestType") != "minecraftModpack":
        raise ValidationError("manifest.json is not a Minecraft modpack")
    loader, loader_version = _cf_loader(manifest)
    raw_files = manifest.get("files")
    if not isinstance(raw_files, list) or len(raw_files) > MAX_PACK_FILES:
        raise ValidationError("The pack lists too many files, or none in a readable form")
    files, seen = [], set()
    for f in raw_files:
        pid, fid = (f.get("projectID"), f.get("fileID")) if isinstance(f, dict) else (None, None)
        if not all(isinstance(x, int) and not isinstance(x, bool) and 0 < x < 2 ** 40 for x in (pid, fid)):
            raise ValidationError("The pack lists a CurseForge file in a form VortexMC does not understand")
        if fid not in seen:
            seen.add(fid)
            files.append({"project_id": str(pid), "file_id": str(fid), "required": f.get("required") is not False})
    folder = manifest.get("overrides") if isinstance(manifest.get("overrides"), str) else "overrides"
    if "/" in folder or "\\" in folder or folder in ("", ".", ".."):
        raise ValidationError("The pack names an invalid overrides folder")
    return {"format": "curseforge", "name": _text(manifest.get("name"), "Modpack", 64), "version": _text(manifest.get("version"), "", 64),
            "summary": "", "author": _text(manifest.get("author"), "", 64), "mc_version": manifest["minecraft"]["version"],
            "loader": loader, "loader_version": loader_version, "notes": [], "files": [], "cf_files": files,
            "overrides": _overrides(infos, [(folder, "all")])}


def read_pack(path: Path) -> dict:
    """Parse the archive at `path`. Raises ValidationError with a readable message for anything wrong."""
    try:
        with zipfile.ZipFile(path) as zf:
            infos = check_zip(zf, max_files=MAX_ARCHIVE_FILES)
            names = {i.filename for i in infos}
            if "modrinth.index.json" in names:
                pack = _read_mrpack(zf, infos)
            elif "manifest.json" in names:
                pack = _read_curseforge(zf, infos)
            else:
                raise ValidationError("This is not a modpack: it has no modrinth.index.json or manifest.json.")
    except zipfile.BadZipFile as e:
        raise ValidationError("This file is not a valid modpack archive") from e
    except OSError as e:
        raise ValidationError(f"Could not read the file: {e}") from e
    if not SAFE_VERSION.match(pack["mc_version"]):
        raise ValidationError("The pack names an invalid Minecraft version")
    return pack


def mr_download_host_ok(url: str) -> bool:
    return host_in(url, MR_HOSTS)


def cf_download_host_ok(url: str) -> bool:
    return host_in(url, CF_HOSTS)
