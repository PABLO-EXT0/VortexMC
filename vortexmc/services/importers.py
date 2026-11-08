"""Bring instances over from other launchers. Sources are found, reviewed, then copied into a NEW instance.

The UI only ever holds source ids. A folder path never comes back from the page; the one way in is the native picker.
An install needs a plan made by `review` for that id, so nothing is imported that was not on the review screen.
Libraries, assets and versions are never taken: the normal Mojang pipeline builds them at the first launch.
"""
from __future__ import annotations

import logging
import os
import shutil
from pathlib import Path
from typing import Any, Callable

from ..core.errors import ConfirmRequired, NetworkError, NotFoundError, ValidationError, VortexError
from ..core.paths import Paths
from ..core.security import risky_jvm_args
from ..core.tasks import Task
from . import import_detect, import_run, import_sources, import_tree
from .import_identify import HOST
from .instances import DEFAULT_MEMORY, Instances, split_args
from .loader_meta import LOADERS
from .modpack_formats import SAFE_VERSION
from .mojang import Mojang

log = logging.getLogger(__name__)

MAX_SOURCES = 1000
DISK_MARGIN = 256 * 1024 ** 2
MAX_SHOWN = 20
MAX_ARGS = 4000
JAVA_NAMES = {"java", "javaw", "java.exe", "javaw.exe"}


def check_java(path: str, source_root: Path | None) -> dict:
    """{path, ok, reason}: a Java path from another launcher. It runs with the user's rights, so it must be an absolute
    path to a real program named java, and never a file that lives inside the folder being imported."""
    if not path:
        return {"path": "", "ok": False, "reason": ""}
    p = Path(path)
    reason = ""
    if not p.is_absolute():
        reason = "It is not a full path."
    elif p.name.lower() not in JAVA_NAMES:
        reason = "It does not point at a Java program."
    else:
        try:
            real = p.resolve()
            if not real.is_file():
                reason = "That file does not exist on this computer."
            elif source_root is not None and real.is_relative_to(source_root.resolve()):
                reason = "It lives inside the folder being imported."
        except (OSError, RuntimeError):
            reason = "That file cannot be read."
    return {"path": path[:300], "ok": not reason, "reason": reason}


def public_source(s: dict) -> dict:
    m = s["mapped"]
    loader = m["loader"] if m["loader"] in LOADERS else ""
    return {"id": s["id"], "kind": s["kind"], "launcher": s["launcher"], "name": s["name"], "path": str(s["root"] or "")[:400],
            "mc_version": m["mc_version"] or (f"latest {m['latest']}" if m["latest"] else ""), "loader": loader,
            "loader_label": LOADERS.get(loader, ""), "loader_version": m["loader_version"] if loader else "",
            "unsupported": m["unsupported"][:4], "problem": s["problem"]}


class Importers:
    def __init__(self, paths: Paths, instances: Instances, mojang: Mojang, store, modrinth,
                 places: Callable[[], list] = import_sources.candidates, loaders=None, prepare: Callable[[str, Task], dict] | None = None):
        self.paths, self.instances, self.mojang, self.store, self.modrinth = paths, instances, mojang, store, modrinth
        self.places, self.loaders, self.prepare = places, loaders, prepare
        self.audit = None
        self._sources: dict[str, dict] = {}

    def _remember(self, found: list[dict]) -> list[dict]:
        own = self.paths.root.resolve()
        out = []
        for s in found:
            root = s["root"]
            if root is not None and root.resolve().is_relative_to(own):
                continue            # VortexMC's own instances are not a source
            kept = self._sources.get(s["id"])
            if kept and kept.get("plan") and kept["root"] == root:
                s = {**s, "plan": kept["plan"], "review": kept["review"]}
            self._sources[s["id"]] = s
            out.append(s)
        while len(self._sources) > MAX_SOURCES:
            self._sources.pop(next(iter(self._sources)))
        return out

    def sources(self) -> dict:
        """What is on this computer in the standard places. Metadata only: no folder is walked."""
        return {"sources": [public_source(s) for s in self._remember(import_sources.detect(self.places()))]}

    def add_folder(self, folder: Path) -> dict:
        """A folder from the native picker: whatever it turns out to hold."""
        try:
            if not folder.is_dir():
                raise ValidationError("That folder is not available.")
            found = self._remember(import_sources.classify(folder.resolve()))
        except OSError as e:
            raise ValidationError(f"That folder cannot be read: {e}") from e
        if not found:
            raise ValidationError("No Minecraft data here: this folder has no instances, launcher profiles, mods, saves or options.txt.")
        return {"sources": [public_source(s) for s in found]}

    def _source(self, source_id: str) -> dict:
        s = self._sources.get(source_id)
        if s is None:
            raise NotFoundError("That source is gone. Look for sources again.")
        return s

    def discard(self, source_id: str) -> None:
        s = self._sources.get(source_id)
        if s is not None:
            s.pop("plan", None)
            s.pop("review", None)

    # --- review ---
    def _resolve_version(self, mapped: dict) -> tuple[str, str]:
        """(Minecraft version, why it cannot be used). Never a crash; offline only means "not checked yet"."""
        mc = mapped["mc_version"]
        try:
            if mapped["latest"]:
                mc = str(self.mojang.list_versions()["latest"].get(mapped["latest"]) or "")
            if mc and not SAFE_VERSION.match(mc):
                return "", "The source names a Minecraft version that cannot be used."
            if mc:
                self.mojang.entry(mc)
        except NetworkError:
            pass
        except VortexError as e:
            return mc, f"{e.message} VortexMC cannot install this version."
        return mc, ""

    def _detect(self, root: Path, files: list[dict], mapped: dict) -> dict:
        """Loader and Minecraft version from the mods themselves, for what the launcher did not write down."""
        releases: list[str] = []
        if not mapped["mc_version"] and not mapped["latest"]:
            try:
                releases = [v["id"] for v in self.mojang.list_versions()["versions"] if v.get("type") == "release"]
            except VortexError:
                releases = []
        try:
            return import_detect.detect(root, files, mapped, releases)
        except OSError:
            return {"loader": "", "loader_from": "", "mc_version": "", "mc_from": "", "counts": {}, "mods_read": 0}

    def _loader_version(self, loader: str, mc: str, stated: str) -> tuple[str, str]:
        """(version, a note). The stated version if the loader has it, otherwise its recommended one. Offline: no version yet."""
        if not loader or not mc or self.loaders is None:
            return stated, ""
        try:
            return self.loaders.meta.resolve(loader, mc, stated)["version"], ""
        except NotFoundError:
            pass
        except NetworkError:
            return stated, f"{LOADERS[loader]}'s version list could not be reached, so its version is chosen when you import."
        try:
            return self.loaders.meta.resolve(loader, mc)["version"], ""
        except NotFoundError:
            return "", f"{LOADERS[loader]} has no version for Minecraft {mc}. Pick another loader or version below."
        except NetworkError:
            return "", f"{LOADERS[loader]}'s version list could not be reached, so its version is chosen when you import."

    def _checked_loader_version(self, loader: str, mc: str, version: str) -> str:
        if self.loaders is None:
            if not SAFE_VERSION.match(version):
                raise ValidationError(f"The source does not name a usable {LOADERS[loader]} version.")
            return version
        if version and not SAFE_VERSION.match(version):
            raise ValidationError(f"{version[:40]} is not a usable {LOADERS[loader]} version.")
        try:
            return self.loaders.meta.resolve(loader, mc, version)["version"]
        except NotFoundError as e:
            raise ValidationError(e.message) from e
        except NetworkError as e:
            raise ValidationError(f"{LOADERS[loader]}'s version list could not be reached. Check your connection and try again.") from e

    def review(self, source_id: str) -> dict:
        """Everything the review screen shows. Same shape as the zip review, plus what only a folder has."""
        s = self._source(source_id)
        if s["problem"] or s["root"] is None:
            raise ValidationError(s["problem"] or "This source has no game files.")
        root, m = s["root"].resolve(), s["mapped"]
        try:
            tree = import_tree.scan(root)
        except OSError as e:
            raise ValidationError(f"That folder cannot be read: {e}") from e
        if not tree["files"]:
            raise ValidationError("This source has no mods, saves or settings to import.")
        files = tree["files"]
        found = self._detect(root, files, m)
        m = {**m, "mc_version": found["mc_version"] or m["mc_version"], "loader": found["loader"] or m["loader"]}
        mc, blocked = self._resolve_version(m)
        loader_version, loader_note = self._loader_version(m["loader"], mc, m["loader_version"] if found["loader_from"] == "stated" else "")
        s["root"] = root
        programs = [f["path"] for f in files if import_tree.is_program(f["path"])]
        jars = sum(1 for f in files if import_tree.is_mod_jar(f["path"]))
        words, args_error = [], ""
        try:
            words = split_args(m["jvm_args"]) if m["jvm_args"] else []
        except ValidationError:
            args_error = "Its JVM arguments cannot be read, so they are left out."
        args_ok = bool(m["jvm_args"]) and not args_error and len(m["jvm_args"]) <= MAX_ARGS
        if m["jvm_args"] and not args_ok and not args_error:
            args_error = "Its JVM arguments are too long, so they are left out."
        java = check_java(m["java_path"], root)
        loader = m["loader"] if m["loader"] in LOADERS else ""
        problems = []
        if loader_note:
            problems.append({"level": "warning", "code": "note", "message": loader_note})
        for label in m["unsupported"]:
            problems.append({"level": "warning", "code": "note", "message": f"It uses {label}, which VortexMC does not support. It imports without it, and mods made for it will not load."})
        if m["commands"]:
            problems.append({"level": "info", "code": "note", "message": "It runs commands before or after the game. VortexMC never runs them."})
        if args_error:
            problems.append({"level": "warning", "code": "note", "message": args_error})
        if not loader and jars:
            problems.append({"level": "info", "code": "note", "message": "VortexMC could not tell which loader these mods need. Choose one below, or the mods will not load."})
        if s["kind"] == "lunar":
            problems.append({"level": "info", "code": "note", "message": "Lunar Client's own built-in mods are part of Lunar and are not brought over; only the extra mods in this folder are."})
        if tree["links"]:
            problems.append({"level": "warning", "code": "note", "message": f"{len(tree['links'])} linked items are left out: links are never followed."})
        if tree["secrets"]:
            problems.append({"level": "info", "code": "note", "message": "Files that look like sign-in data were left out and not opened."})
        if tree["odd"]:
            problems.append({"level": "info", "code": "note", "message": f"{len(tree['odd'])} items cannot be imported (unusual names or special files)."})
        problems.append({"level": "info", "code": "note", "message": "Libraries, assets and game versions are not copied: they download the first time you press Play. Accounts are never read."})
        try:
            free = shutil.disk_usage(self.paths.root).free
        except OSError:
            free = -1
        selected = sum(c["bytes"] for c in tree["categories"] if c["on"])
        review = {"handle": source_id, "kind": "instance", "format": "launcher", "launcher_kind": s["kind"], "launcher": s["launcher"], "name": s["name"], "version": "",
                  "summary": "", "author": "", "mc_version": mc, "needs_version": not mc and not blocked, "loader": loader, "loader_label": LOADERS.get(loader, "Vanilla"),
                  "loader_version": loader_version if loader else "", "loader_from": found["loader_from"], "mc_from": found["mc_from"],
                  "detected": {"mods_read": found["mods_read"], "counts": found["counts"]}, "can_choose": True, "source": "launcher", "source_name": s["launcher"], "source_path": str(root)[:400],
                  "files": 0, "download_bytes": 0, "hosts": [], "optional": [], "skipped": [], "server_only": 0,
                  "overrides": {"files": len(files), "bytes": sum(f["size"] for f in files), "jars": jars},
                  "total_files": len(files), "total_bytes": sum(f["size"] for f in files),
                  "programs": programs[:MAX_SHOWN], "program_count": len(programs),
                  "args": risky_jvm_args(words), "jvm_args": m["jvm_args"] if args_ok else "", "launch_commands": m["commands"], "problems": problems,
                  "categories": tree["categories"], "left_out": tree["left_out"], "links": tree["links"][:MAX_SHOWN], "link_count": len(tree["links"]),
                  "java": java, "memory_mb": m["memory_mb"] or DEFAULT_MEMORY, "memory_stated": bool(m["memory_mb"]), "width": m["width"], "height": m["height"],
                  "disk": {"free": free, "margin": DISK_MARGIN, "ok": free < 0 or free >= selected + DISK_MARGIN},
                  "identify": {"host": HOST, "mods": jars}, "blocked": blocked}
        s["plan"], s["review"] = {"files": files, "args_ok": args_ok}, review
        return review

    # --- installing ---
    def _chosen(self, plan: dict, review: dict, wanted: Any) -> list[dict]:
        known = {c["id"] for c in review["categories"]}
        ids = {c["id"] for c in review["categories"] if c["on"]} if wanted is None else set(wanted)
        if not ids <= known:
            raise ValidationError("Unknown import category")
        files = [f for f in plan["files"] if f["category"] in ids]
        if not files:
            raise ValidationError("Choose at least one kind of file to import.")
        return files

    def prepare_install(self, source_id: str, options: dict) -> tuple[dict, Callable[[Task], dict]]:
        s = self._source(source_id)
        plan, review = s.get("plan"), s.get("review")
        if not plan or not review:
            raise ValidationError("Review this import first.")
        if review["blocked"]:
            raise ValidationError(review["blocked"])
        if not options.get("confirmed"):
            raise ConfirmRequired("Confirm the import first.", details={"needs": "confirmed"})
        files = self._chosen(plan, review, options.get("categories"))
        if any(import_tree.is_program(f["path"]) for f in files) and not options.get("accept_programs"):
            raise ValidationError("This source contains programs or scripts. Confirm that you trust it first.", details={"needs": "accept_programs"})
        mc = str(options.get("mc_version") or "").strip() or review["mc_version"]
        if not SAFE_VERSION.match(mc):
            raise ValidationError("Say which Minecraft version this instance uses", details={"needs": "mc_version"})
        self.mojang.entry(mc)       # an unknown version fails here, readably
        loader, lv = review["loader"], review["loader_version"]
        if "loader" in options:       # the person picked: "" is a real answer (vanilla)
            loader, lv = str(options["loader"] or ""), str(options.get("loader_version") or "")
            if loader and loader not in LOADERS:
                raise ValidationError("That loader is not one VortexMC supports.")
        elif mc != review["mc_version"]:
            lv = ""
        if loader:
            lv = self._checked_loader_version(loader, mc, lv)
        need = sum(f["size"] for f in files) + DISK_MARGIN
        try:
            free = shutil.disk_usage(self.paths.root).free
        except OSError:
            free = None
        if free is not None and free < need:
            raise ValidationError("There is not enough free disk space for this import.", details={"needs": "disk", "free": free, "required": need})
        java = check_java(review["java"]["path"], s["root"]) if options.get("use_java") else None
        if java is not None and not java["ok"]:
            raise ValidationError(f"That Java path cannot be used. {java['reason']}")
        instance = self.instances.create(options.get("name") or review["name"], mc, loader=loader, loader_version=lv, memory_mb=review["memory_mb"])
        patch: dict[str, Any] = {}
        if review["width"] and review["height"]:
            patch.update(width=review["width"], height=review["height"])
        if options.get("use_args") and plan["args_ok"]:
            patch["jvm_args"] = s["mapped"]["jvm_args"]
        if java is not None:
            patch["java_path"] = review["java"]["path"]
        if patch:
            try:
                instance = self.instances.update(instance["id"], patch)
            except VortexError:
                self.instances.delete(instance["id"])
                raise
        if self.audit is not None:
            for field in ("jvm_args", "java_path"):
                if field in patch:
                    self.audit.record(f"{field}_change", instance=instance["id"], value=os.path.basename(patch[field])[:120] if field == "java_path" else patch[field][:120],
                                      risky=any(a["level"] == "red" for a in review["args"]) if field == "jvm_args" else False)

        def finished() -> None:
            self.discard(source_id)
        ready = self.prepare if options.get("prepare") and self.prepare else None
        return instance, import_run.job(self.paths, self.instances, s, instance, files, options, modrinth=self.modrinth, store=self.store, audit=self.audit,
                                        done=finished, prepare=ready)
