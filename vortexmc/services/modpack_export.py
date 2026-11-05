"""Exporting an instance as a modpack: Modrinth `.mrpack` or a CurseForge zip, written to VortexMC's exports folder.

Only content that can be re-downloaded is listed by reference: for .mrpack, mods that Modrinth still knows by their
exact file hash; for CurseForge, files installed from CurseForge. Anything else (other site, edited jar, jars you
dropped in by hand) is left out unless you choose to bundle it, because its author may not allow redistribution.
Config folders are bundled as overrides; save files, logs, screenshots, options and launcher data never are.
"""
from __future__ import annotations

import json
import os
import re
import zipfile
from pathlib import Path
from typing import Callable

from ..core.errors import FileSystemError, ValidationError
from ..core.paths import Paths
from ..core.security import hash_file
from ..core.tasks import Task
from .content_store import ContentStore, on_disk
from .instances import Instances
from .modpack_formats import MR_KEYS

FORMATS = ("mrpack", "curseforge")
CONFIG_ROOTS = ("config", "defaultconfigs", "kubejs", "scripts")
CONTENT_DIRS = {"mods": ".jar", "resourcepacks": ".zip", "shaderpacks": ".zip"}
SECRET_HINTS = ("token", "secret", "password", "apikey", "api_key", "credential", "private", ".key", ".pem", ".p12", ".pfx", ".log")
MAX_CONFIG_FILE = 25 * 1024 * 1024
MAX_CONFIG_FILES = 5000
SHOWN = 50
LOADER_KEY = {v: k for k, v in MR_KEYS.items()}


def _slug(text: str) -> str:
    return re.sub(r"[^a-z0-9]+", "-", text.lower()).strip("-")[:40] or "modpack"


def _clean(opts: dict) -> dict:
    fmt = opts.get("format", "mrpack")
    if fmt not in FORMATS:
        raise ValidationError("Choose .mrpack or CurseForge zip")
    text = lambda key, default, n: (opts.get(key) if isinstance(opts.get(key), str) else default).strip()[:n] or default  # noqa: E731
    return {"format": fmt, "name": text("name", "My modpack", 64), "version": text("version", "1.0.0", 32),
            "summary": text("summary", "", 300) if fmt == "mrpack" else "", "author": text("author", "", 64),
            "include_other": opts.get("include_other") is True, "include_configs": opts.get("include_configs") is not False}


def _bundled(c: dict, opts: dict) -> list[dict]:
    return [o for o in c["other"] if not o.get("blocked")] if opts["include_other"] else []


def _left_out(c: dict, opts: dict) -> list[dict]:
    return [o for o in c["other"] if o.get("blocked") or not opts["include_other"]]


class Exporter:
    def __init__(self, paths: Paths, instances: Instances, store: ContentStore, modrinth, is_active: Callable[[str], bool]):
        self.paths, self.instances, self.store, self.modrinth, self.is_active = paths, instances, store, modrinth, is_active

    # --- what would go in ---
    def _collect(self, instance_id: str, opts: dict) -> dict:
        instance = self.instances.get(instance_id)
        if instance.get("type") == "horizon":
            raise ValidationError("Horizon instances cannot be exported as Modrinth or CurseForge modpacks.")
        game = self.instances.game_dir(instance_id)
        tracked, listed, other, disabled = self.store.read(instance_id), [], [], 0
        seen: set[str] = set()
        for path, e in sorted(tracked.items()):
            state = on_disk(game, path)
            if state is None or e.get("kind") not in ("mod", "resourcepack", "shader"):
                continue
            seen.add(path)
            if state == "disabled":
                disabled += 1
                continue
            file = game / path
            ok_ref = (e.get("source") == "modrinth" and e.get("project_id") and e.get("version_id")) if opts["format"] == "mrpack" \
                else (e.get("source") == "curseforge" and str(e.get("project_id", "")).isdigit() and str(e.get("version_id", "")).isdigit())
            (listed if ok_ref else other).append({"path": path, "title": e.get("title") or file.name, "entry": e, "file": file})
        for folder, ext in CONTENT_DIRS.items():   # files dropped in by hand
            for f in sorted((game / folder).iterdir()) if (game / folder).is_dir() else []:
                rel = f"{folder}/{f.name}"
                if f.is_file() and f.name.lower().endswith(ext) and rel not in seen:
                    other.append({"path": rel, "title": f.name, "entry": {}, "file": f})
        for item in other:   # CurseForge's terms: its files travel by reference, never inside someone else's archive
            if (item.get("entry") or {}).get("source") == "curseforge":
                item["blocked"] = True
                item["why"] = "From CurseForge, whose files can only be shared by reference."
        known = {}
        if opts["format"] == "mrpack" and listed:   # Modrinth must know the exact file, or it cannot be listed
            for item in listed:
                item["sha1"] = hash_file(item["file"])
            known = self.modrinth.files_by_hashes(sorted({i["sha1"] for i in listed}))
            for item in [i for i in listed if i["sha1"] not in known]:
                listed.remove(item)
                other.append({**item, "why": "Modrinth does not know this exact file (it was changed or came from elsewhere)."})
        configs = self._configs(game) if opts["include_configs"] else []
        return {"instance": instance, "game": game, "listed": listed, "other": other, "disabled": disabled, "known": known, "configs": configs}

    def _configs(self, game: Path) -> list[Path]:
        out: list[Path] = []
        for root in CONFIG_ROOTS:
            base = game / root
            for dirpath, dirs, names in os.walk(base, followlinks=False) if base.is_dir() else []:
                dirs[:] = [d for d in dirs if not (Path(dirpath) / d).is_symlink()]
                for n in names:
                    f = Path(dirpath) / n
                    low = n.lower()
                    try:
                        if f.is_symlink() or any(h in low for h in SECRET_HINTS) or f.stat().st_size > MAX_CONFIG_FILE:
                            continue
                    except OSError:
                        continue
                    out.append(f)
                    if len(out) > MAX_CONFIG_FILES:
                        raise ValidationError("The config folders hold too many files to bundle. Clean them up or turn config bundling off.")
        return out

    def file_name(self, opts: dict) -> str:
        return f"{_slug(opts['name'])}-{_slug(opts['version'])}" + (".mrpack" if opts["format"] == "mrpack" else ".zip")

    def preview(self, instance_id: str, options: dict) -> dict:
        opts = _clean(options)
        c = self._collect(instance_id, opts)
        return {"format": opts["format"], "file_name": self.file_name(opts), "listed": len(c["listed"]),
                "bundled": len(_bundled(c, opts)), "disabled": c["disabled"],
                "left_out": [{"title": o["title"], "reason": o.get("why") or "Not listed on this site, so it is not shared by reference."}
                             for o in _left_out(c, opts)[:SHOWN]],
                "left_out_count": len(_left_out(c, opts)),
                "config_files": len(c["configs"]), "config_bytes": sum(f.stat().st_size for f in c["configs"])}

    # --- writing ---
    def write(self, instance_id: str, options: dict, task: Task) -> dict:
        if self.is_active(instance_id):
            raise ValidationError("Stop the game first")
        opts = _clean(options)
        task.update(0.05, "Collecting what to export")
        c = self._collect(instance_id, opts)
        inst, game = c["instance"], c["game"]
        loader, loader_version = inst.get("loader") or "", inst.get("loader_version") or ""
        bundled = _bundled(c, opts)
        dest_dir = self.paths.exports_dir
        dest_dir.mkdir(parents=True, exist_ok=True)
        final = dest_dir / self.file_name(opts)
        n = 1
        while final.exists():
            n += 1
            final = dest_dir / f"{final.stem.rsplit('-copy', 1)[0]}-copy{n}{final.suffix}"
        tmp = final.with_name(final.name + ".part")
        try:
            with zipfile.ZipFile(tmp, "w", zipfile.ZIP_DEFLATED, strict_timestamps=False) as zf:
                if opts["format"] == "mrpack":
                    deps = {"minecraft": inst["mc_version"], **({LOADER_KEY[loader]: loader_version} if loader and loader_version else {})}
                    files = []
                    for item in c["listed"]:
                        k = c["known"][item["sha1"]]
                        files.append({"path": item["path"], "hashes": {"sha1": item["sha1"], "sha512": k["sha512"] or hash_file(item["file"], "sha512")},
                                      "downloads": [k["url"]], "fileSize": item["file"].stat().st_size})
                    zf.writestr("modrinth.index.json", json.dumps({"formatVersion": 1, "game": "minecraft", "versionId": opts["version"], "name": opts["name"],
                                                                   "summary": opts["summary"], "files": files, "dependencies": deps}, indent=2))
                else:
                    mods = [{"projectID": int(i["entry"]["project_id"]), "fileID": int(i["entry"]["version_id"]), "required": True} for i in c["listed"]]
                    loaders = [{"id": f"{loader}-{loader_version}", "primary": True}] if loader and loader_version else []
                    zf.writestr("manifest.json", json.dumps({"minecraft": {"version": inst["mc_version"], "modLoaders": loaders}, "manifestType": "minecraftModpack",
                                                             "manifestVersion": 1, "name": opts["name"], "version": opts["version"], "author": opts["author"],
                                                             "files": mods, "overrides": "overrides"}, indent=2))
                prefix = "overrides/"
                extra = [(b["file"], b["path"]) for b in bundled] + [(f, f.relative_to(game).as_posix()) for f in c["configs"]]
                for k, (src, rel) in enumerate(extra):
                    if k % 25 == 0:
                        task.check_cancelled()
                        task.update(0.2 + 0.75 * k / max(1, len(extra)), "Adding files")
                    zf.write(src, prefix + rel)
            os.replace(tmp, final)
        except OSError as e:
            raise FileSystemError(f"Could not write the export: {e}") from e
        finally:
            tmp.unlink(missing_ok=True)
        left = len(_left_out(c, opts))
        task.update(1.0, f"Exported {final.name}" + (f" ({left} files left out)" if left else ""))
        return {"file": final.name, "listed": len(c["listed"]), "bundled": len(bundled), "left_out": left}

