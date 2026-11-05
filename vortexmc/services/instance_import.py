"""Import an instance from a .zip: review first, then install as a NEW instance. Nothing in the file is trusted.

Understood layouts: a VortexMC instance backup (`minecraft/` + `content.json`), a zip with `instance.json`, a Prism or
MultiMC-style export (`mmc-pack.json` + `instance.cfg`, game files in `minecraft/` or `.minecraft/`), or a bare game
folder (`mods/`, `saves/`, `config/`, `options.txt`).

What is and is not carried over:
  game files      copied into the new instance after `check_zip` (traversal, links, bombs, size and count caps) and
                  `safe_join`; VortexMC's own `.vortex/` folder is refused
  provenance      `content.json` from the file is IGNORED: it could claim that its own files were verified
  JVM arguments   shown in the review; applied only when the person ticks "use these arguments"
  Java path, wrapper / pre-launch / post-exit commands   never applied (shown so the person knows they were left out)
"""
from __future__ import annotations

import json
import logging
import shutil
import uuid
import zipfile
from pathlib import Path
from typing import Callable

from ..core.errors import FileSystemError, ValidationError
from ..core.paths import Paths
from ..core.security import check_zip, extract_member, is_executable_name, read_member, risky_jvm_args, safe_join
from ..core.tasks import Task
from .instances import MEMORY_RANGE, Instances, split_args
from .loader_meta import LOADERS
from .modpack_files import PackFiles
from .modpack_formats import SAFE_VERSION, game_path
from .mojang import Mojang

log = logging.getLogger(__name__)

MAX_FILES, MAX_TOTAL, MAX_MEMBER = 50_000, 6 * 1024 ** 3, 1024 ** 3
META_LIMIT = 256 * 1024
ROOTS = ("minecraft", ".minecraft")
GAME_MARKERS = ("mods", "saves", "config", "options.txt", "resourcepacks", "shaderpacks", "servers.dat")
MMC_LOADERS = {"net.fabricmc.fabric-loader": "fabric", "org.quiltmc.quilt-loader": "quilt", "net.minecraftforge": "forge",
               "net.neoforged": "neoforge"}
COMMAND_KEYS = ("PreLaunchCommand", "WrapperCommand", "PostExitCommand")
MAX_SHOWN = 20


def parse_cfg(text: str) -> dict[str, str]:
    """instance.cfg is `key=value` lines (an ini without sections). Only short plain values are kept."""
    out = {}
    for line in text.splitlines()[:500]:
        if "=" in line and not line.lstrip().startswith(("#", ";", "[")):
            k, v = line.split("=", 1)
            out[k.strip()[:40]] = v.strip().strip('"')[:2000]
    return out


def find_layout(names: list[str]) -> tuple[str, str]:
    """(folder inside the zip that holds the game files, folder that holds the metadata files). "" = the zip's root."""
    tops = {n.split("/")[0] for n in names}
    for base in ("", *(tops if len(tops) == 1 else ())):
        prefix = f"{base}/" if base else ""
        for root in ROOTS:
            if any(n.startswith(f"{prefix}{root}/") for n in names):
                return f"{prefix}{root}", base
        if any(n.startswith(f"{prefix}{m}/") or n == f"{prefix}{m}" for n in names for m in GAME_MARKERS):
            return base, base
    raise ValidationError("This zip does not look like a Minecraft instance: it has no minecraft folder, mods, saves or config.")


class InstanceImport:
    def __init__(self, paths: Paths, instances: Instances, mojang: Mojang, files: PackFiles):
        self.paths, self.instances, self.mojang, self.files = paths, instances, mojang, files
        self.audit = None   # the local audit log, set by GameServices

    # --- reading ---
    def _meta(self, zf: zipfile.ZipFile, names: list[str], base: str) -> dict:
        """What the archive says about itself: {name, mc_version, loader, loader_version, memory_mb, jvm_args, commands, java_path}."""
        prefix = f"{base}/" if base else ""
        out = {"name": "", "mc_version": "", "loader": "", "loader_version": "", "memory_mb": 0, "jvm_args": "", "java_path": "", "commands": []}

        def member(name: str) -> bytes | None:
            return read_member(zf, f"{prefix}{name}", META_LIMIT) if f"{prefix}{name}" in names else None
        try:
            raw = member("instance.json")
            if raw:
                data = json.loads(raw.decode("utf-8"))
                if isinstance(data, dict):
                    for k in ("name", "mc_version", "loader", "loader_version", "jvm_args", "java_path"):
                        out[k] = data[k].strip()[:200] if isinstance(data.get(k), str) else ""
                    out["memory_mb"] = data["memory_mb"] if isinstance(data.get("memory_mb"), int) else 0
            raw = member("mmc-pack.json")
            if raw:
                data = json.loads(raw.decode("utf-8"))
                for c in data.get("components", []) if isinstance(data, dict) else []:
                    uid, ver = (c.get("uid"), c.get("version")) if isinstance(c, dict) else (None, None)
                    if uid == "net.minecraft" and isinstance(ver, str):
                        out["mc_version"] = ver
                    elif uid in MMC_LOADERS and isinstance(ver, str):
                        out["loader"], out["loader_version"] = MMC_LOADERS[uid], ver
            raw = member("instance.cfg")
            if raw:
                cfg = parse_cfg(raw.decode("utf-8", "replace"))
                out["name"] = out["name"] or cfg.get("name", "")[:64]
                if not out["jvm_args"] and cfg.get("OverrideJavaArgs", "").lower() == "true":
                    out["jvm_args"] = cfg.get("JvmArgs", "")
                out["java_path"] = out["java_path"] or cfg.get("JavaPath", "")
                mem = cfg.get("MaxMemAlloc", "")
                out["memory_mb"] = out["memory_mb"] or (int(mem) if mem.isdigit() else 0)
                out["commands"] = [{"name": k, "value": cfg[k][:200]} for k in COMMAND_KEYS if cfg.get(k)]
        except (ValueError, UnicodeDecodeError, AttributeError) as e:
            raise ValidationError("The instance description inside the zip is not readable") from e
        return out

    def _read(self, handle: str) -> dict:
        entry = self.files.get(handle)
        if entry.get("instance") is None:
            try:
                zf = zipfile.ZipFile(entry["path"])
            except (OSError, zipfile.BadZipFile) as e:
                raise ValidationError("That file is not a readable zip") from e
            with zf:
                infos = check_zip(zf, max_files=MAX_FILES, max_total=MAX_TOTAL, max_member=MAX_MEMBER)
                names = [i.filename for i in infos]
                game, base = find_layout(names)
                meta = self._meta(zf, names, base)
            prefix = f"{game}/" if game else ""
            members = []
            for info in infos:
                if info.filename.startswith(prefix) and info.filename != prefix.rstrip("/"):
                    rel = game_path(info.filename[len(prefix):])
                    members.append({"member": info.filename, "path": rel, "size": info.file_size})
            if not members:
                raise ValidationError("The instance in this zip has no game files")
            entry["instance"] = {"meta": meta, "members": members}
        return entry["instance"]

    def review(self, handle: str) -> dict:
        entry = self.files.get(handle)
        data = self._read(handle)
        meta, members = data["meta"], data["members"]
        programs = [m["path"] for m in members if is_executable_name(m["path"]) or (m["path"].lower().endswith(".jar") and not m["path"].startswith("mods/"))]
        mods = sum(1 for m in members if m["path"].startswith("mods/") and m["path"].lower().endswith(".jar"))
        args = risky_jvm_args(split_args(meta["jvm_args"])) if meta["jvm_args"] else []
        problems = []
        if programs:
            problems.append({"level": "warning", "code": "programs", "message": f"The zip holds {len(programs)} program or script file{'s' if len(programs) != 1 else ''} that run outside the game."})
        notes = []
        if meta["java_path"]:
            notes.append("It sets its own Java program. VortexMC ignores that and uses its own Java.")
        if meta["commands"]:
            notes.append("It runs commands before or after the game. VortexMC never runs them.")
        problems += [{"level": "info", "code": "note", "message": n} for n in notes]
        problems.append({"level": "info", "code": "note", "message": "Records of where files came from are not imported: every mod here will show as added by hand."})
        loader = meta["loader"] if meta["loader"] in LOADERS else ""
        return {"handle": handle, "kind": "instance", "format": "instance", "name": (meta["name"] or Path(entry["name"]).stem)[:64], "version": "", "summary": "",
                "author": "", "mc_version": meta["mc_version"], "needs_version": not meta["mc_version"], "loader": loader,
                "loader_label": LOADERS.get(loader, "Vanilla"), "loader_version": meta["loader_version"] if loader else "",
                "source": "file", "source_name": entry["name"], "files": 0, "download_bytes": 0, "hosts": [], "optional": [], "skipped": [],
                "server_only": 0, "overrides": {"files": len(members), "bytes": sum(m["size"] for m in members), "jars": mods},
                "total_files": len(members), "total_bytes": sum(m["size"] for m in members),
                "programs": programs[:MAX_SHOWN], "program_count": len(programs),
                "args": args, "jvm_args": meta["jvm_args"][:500], "launch_commands": meta["commands"], "problems": problems}

    # --- installing ---
    def prepare_install(self, handle: str, options: dict) -> tuple[dict, Callable[[Task], dict]]:
        review = self.review(handle)
        entry, data = self.files.get(handle), self._read(handle)
        if review["program_count"] and not options.get("accept_programs"):
            raise ValidationError("This zip contains programs or scripts. Confirm that you trust it first.", details={"needs": "accept_programs"})
        mc = review["mc_version"] or str(options.get("mc_version") or "").strip()
        if not SAFE_VERSION.match(mc):
            raise ValidationError("Say which Minecraft version this instance uses", details={"needs": "mc_version"})
        self.mojang.entry(mc)   # an unknown version fails here, readably
        loader, lv = review["loader"], review["loader_version"]
        if loader and not SAFE_VERSION.match(lv):
            raise ValidationError("The zip names an invalid loader version")
        memory = data["meta"]["memory_mb"]
        instance = self.instances.create(options.get("name") or review["name"], mc, loader=loader, loader_version=lv,
                                         memory_mb=memory if MEMORY_RANGE[0] <= memory <= MEMORY_RANGE[1] else 4096)
        if options.get("use_args") and data["meta"]["jvm_args"]:
            try:
                self.instances.update(instance["id"], {"jvm_args": data["meta"]["jvm_args"]})
            except ValidationError:
                log.info("The imported JVM arguments were not valid and were left out")

        def run(task: Task) -> dict:
            stage = self.paths.tmp_dir / f"import-{uuid.uuid4().hex[:10]}"
            try:
                with zipfile.ZipFile(entry["path"]) as zf:
                    infos = {i.filename: i for i in zf.infolist()}
                    members = data["members"]
                    for n, m in enumerate(members):
                        if n % 50 == 0:
                            task.check_cancelled()
                            task.update(0.95 * n / max(1, len(members)), "Unpacking the instance")
                        extract_member(zf, infos[m["member"]], safe_join(stage, m["path"]), limit=MAX_MEMBER)
                game = self.instances.game_dir(instance["id"])
                shutil.rmtree(game, ignore_errors=True)
                shutil.move(str(stage), game)
                if self.audit is not None:
                    self.audit.record("import", kind="instance", label=instance["name"], instance=instance["id"], files=len(members), args=bool(options.get("use_args")))
                task.update(1.0, f"Imported {instance['name']}")
                return {"instance_id": instance["id"]}
            except BaseException as e:
                try:
                    self.instances.delete(instance["id"])
                except Exception:   # noqa: BLE001
                    log.warning("Could not remove the unfinished instance %s", instance["id"])
                if isinstance(e, (OSError, zipfile.BadZipFile)):
                    raise FileSystemError(f"Could not import the instance: {e}") from e
                raise
            finally:
                shutil.rmtree(stage, ignore_errors=True)
                self.files.drop(handle)
        return instance, run
