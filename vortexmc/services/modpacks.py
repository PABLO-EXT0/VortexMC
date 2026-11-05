"""Modpacks: review a pack (from a file or a site), install it as a new instance, keep it updatable.

Installs go through the shared pipeline: downloads are staged and hash-verified by `Applier`, files land in the
instance only when everything arrived, and what was installed is recorded in content.json (per file) and in the
instance's modpack record. A failed or cancelled install removes the instance it created.
"""
from __future__ import annotations

import logging
import shutil
import uuid
import zipfile
from pathlib import Path
from typing import Callable

from ..core.errors import FileSystemError, NotFoundError, ValidationError
from ..core.fsutil import inside
from ..core.paths import Paths
from ..core.security import check_zip, extract_member, is_executable_name
from ..core.tasks import Task
from .content import Content
from .content_apply import Applier, _move
from .content_types import check_ref, download_host_ok
from .downloader import Downloader
from .instances import Instances
from .loader_meta import LOADERS, LoaderMeta
from .modpack_files import PackFiles
from .modpack_formats import read_pack
from .modpack_resolve import HostOk, default_host_ok, resolve
from .modpack_state import read_record, view, write_record
from .mojang import Mojang

log = logging.getLogger(__name__)
MAX_SHOWN = 20


def _plans(items: list[dict]) -> list[dict]:
    """Install-plan shaped groups (one per content kind) for `Applier`."""
    plans: dict[str, dict] = {}
    for i in items:
        plans.setdefault(i["kind"], {"kind": i["kind"], "items": []})["items"].append(i)
    return list(plans.values())


class Modpacks:
    def __init__(self, paths: Paths, dl: Downloader, instances: Instances, content: Content, mojang: Mojang,
                 loader_meta: LoaderMeta, is_active: Callable[[str], bool], *, archive_host_ok: Callable[[str], bool] = download_host_ok,
                 pack_host_ok: HostOk = default_host_ok):
        self.paths, self.instances, self.content, self.mojang, self.is_active = paths, instances, content, mojang, is_active
        self.loader_meta = loader_meta
        self.archive_host_ok, self.pack_host_ok = archive_host_ok, pack_host_ok
        self.files = PackFiles(paths.tmp_dir, dl)
        self.audit = None   # the local audit log, set by GameServices
        self.applier = Applier(paths, dl, instances, content.store, content.snapshots,
                               lambda u: pack_host_ok("mrpack", u) or pack_host_ok("curseforge", u))

    # --- getting an archive ---
    def pick(self, src: Path) -> dict:
        return self.files.from_disk(src)

    def fetch(self, source: str, project_id: str, version_id: str) -> tuple[str, Callable[[Task], None]]:
        """Reserve a handle for a modpack version from Modrinth/CurseForge; the returned function downloads it."""
        client = self.content._client(source)
        project_id, version_id = check_ref(project_id, "project id"), check_ref(version_id, "version id")
        handle, _ = self.files.new("modpack", {"source": source, "project_id": project_id, "version_id": version_id})

        def run(task: Task) -> None:
            try:
                task.update(0.0, "Looking up the modpack")
                ver = client.version(project_id, version_id)
                f = ver["file"]
                if not f:
                    raise ValidationError(f"{ver['name']} can only be downloaded from its website.")
                if not self.archive_host_ok(f["url"]):
                    raise ValidationError("The modpack is hosted outside the trusted download sites, so it was not downloaded.")
                if not str(f["name"]).lower().endswith((".mrpack", ".zip")):
                    raise ValidationError(f"Unexpected modpack file type: {f['name']}")
                self.files.set_origin(handle, title=ver["name"], number=ver["number"])
                self.files.download(handle, f["url"], f["size"], f["sha1"], task)
            except BaseException:
                self.files.drop(handle)
                raise
        return handle, run

    def discard(self, handle: str) -> None:
        self.files.get(handle)
        self.files.drop(handle)

    # --- reading ---
    def parsed(self, handle: str) -> tuple[dict, dict, dict]:
        """(pack, resolved items, file entry), parsed and looked up once per handle."""
        entry = self.files.get(handle)
        if entry["pack"] is None:
            pack = read_pack(entry["path"])
            self.mojang.entry(pack["mc_version"])   # unknown Minecraft versions fail here, readably
            entry["resolved"] = resolve(pack, self.content.clients, self.pack_host_ok)
            entry["pack"] = pack
        return entry["pack"], entry["resolved"], entry

    def loader_version(self, pack: dict) -> tuple[str, str]:
        """(version to install, note). The pinned build when it exists, else the recommended one with a note."""
        loader = pack["loader"]
        if not loader:
            return "", ""
        try:
            return self.loader_meta.resolve(loader, pack["mc_version"], pack["loader_version"])["version"], ""
        except NotFoundError:
            best = self.loader_meta.resolve(loader, pack["mc_version"], "")["version"]
            return best, f"{LOADERS[loader]} {pack['loader_version']} is not listed for Minecraft {pack['mc_version']}. {best} will be used instead."

    @staticmethod
    def programs(pack: dict, res: dict) -> list[str]:
        """Files that would run outside the game: programs and scripts, and jar files that are not mods."""
        exe = [o["path"] for o in pack["overrides"] if is_executable_name(o["path"])]
        exe += [i["path"] for i in res["items"] if i["kind"] == "other" and is_executable_name(i["path"])]
        exe += [o["path"] for o in pack["overrides"] if o["path"].lower().endswith(".jar") and not o["path"].startswith("mods/")
                and not is_executable_name(o["path"])]   # a program file hidden among the game's own files
        return exe

    def review(self, handle: str) -> dict:
        pack, res, entry = self.parsed(handle)
        exe = self.programs(pack, res)
        _, loader_note = self.loader_version(pack)
        problems = [{"level": "warning", "code": "skipped", "message": f"{len(res['skipped'])} file{'s' if len(res['skipped']) != 1 else ''} cannot be installed automatically."}
                    ] if res["skipped"] else []
        if exe:
            problems.append({"level": "warning", "code": "programs", "message": f"The pack ships {len(exe)} program or script file{'s' if len(exe) != 1 else ''} that run outside the game."})
        if loader_note:
            problems.append({"level": "warning", "code": "loader", "message": loader_note})
        problems += [{"level": "info", "code": "note", "message": n} for n in pack["notes"]]
        origin = entry["origin"]
        return {"handle": handle, "kind": "modpack", "args": [], "jvm_args": "", "launch_commands": [], "needs_version": False,
                "total_files": sum(1 for i in res["items"] if not i["optional"]) + len(pack["overrides"]),
                "total_bytes": res["bytes"] + sum(o["size"] for o in pack["overrides"]), "format": pack["format"], "name": pack["name"], "version": pack["version"], "summary": pack["summary"],
                "author": pack["author"], "mc_version": pack["mc_version"], "loader": pack["loader"], "loader_label": LOADERS.get(pack["loader"], "Vanilla"),
                "loader_version": pack["loader_version"],
                "source": origin.get("source", "file"), "source_name": entry["name"] if origin.get("source") == "file" else origin.get("title", ""),
                "files": sum(1 for i in res["items"] if not i["optional"]), "download_bytes": res["bytes"], "hosts": res["hosts"],
                "optional": [{"path": i["path"], "title": i["title"], "size": i["file"]["size"]} for i in res["items"] if i["optional"]],
                "skipped": res["skipped"][:200], "server_only": res["server_only"],
                "overrides": {"files": len(pack["overrides"]), "bytes": sum(o["size"] for o in pack["overrides"]),
                              "jars": sum(1 for o in pack["overrides"] if o["path"].lower().endswith(".jar"))},
                "programs": exe[:MAX_SHOWN], "program_count": len(exe), "problems": problems}

    # --- overrides ---
    def stage_overrides(self, archive: Path, overrides: list[dict], stage: Path, task: Task, span: tuple[float, float]) -> list[dict]:
        """Unpack the pack's own files into `stage` (checked, size-capped). Returns them with their sha1."""
        out = []
        try:
            with zipfile.ZipFile(archive) as zf:
                infos = {i.filename: i for i in check_zip(zf)}
                for n, o in enumerate(overrides):
                    if n % 50 == 0:
                        task.check_cancelled()
                        task.update(span[0] + (span[1] - span[0]) * n / max(1, len(overrides)), "Unpacking the pack's own files")
                    dest = stage / str(n)
                    out.append({**o, "staged": dest, "sha1": extract_member(zf, infos[o["member"]], dest)})
        except (zipfile.BadZipFile, KeyError, OSError) as e:
            raise ValidationError(f"Could not unpack the modpack: {e}") from e
        return out

    def merge_overrides(self, instance_id: str, staged: list[dict], change=None) -> int:
        """Move staged override files into the game folder. A `change` keeps the old copies so they can be undone."""
        game, count = self.instances.game_dir(instance_id), 0
        for o in staged:
            final = inside(game, o["path"])
            try:
                if change:
                    change.save(o["path"])
                final.parent.mkdir(parents=True, exist_ok=True)
                _move(o["staged"], final)
            except OSError as e:
                raise FileSystemError(f"Could not write {o['path']}: {e}") from e
            if change:
                change.added.append(o["path"])   # undoing removes what was written, then puts the saved copy back
            count += 1
        return count

    # --- install as a new instance ---
    def prepare_install(self, handle: str, options: dict) -> tuple[dict, Callable[[Task], None]]:
        """Check the choices and create the instance. The returned function does the (slow) work and removes the
        instance again if it fails or is cancelled."""
        pack, res, entry = self.parsed(handle)
        optional = {i["path"] for i in res["items"] if i["optional"]}
        chosen = {p for p in options.get("optional", []) if p in optional}
        if res["skipped"] and not options.get("accept_skipped"):
            raise ValidationError("Some files in this pack cannot be installed automatically. Confirm to install without them.", details={"needs": "accept_skipped"})
        if self.programs(pack, res) and not options.get("accept_programs"):
            raise ValidationError("This pack contains programs or scripts. Confirm that you trust it first.", details={"needs": "accept_programs"})
        items = [i for i in res["items"] if not i["optional"] or i["path"] in chosen]
        version, _ = self.loader_version(pack)
        name = options.get("name") or pack["name"]
        instance = self.instances.create(name, pack["mc_version"], loader=pack["loader"], loader_version=version)

        def run(task: Task) -> dict:
            stage = self.paths.tmp_dir / f"modpack-{uuid.uuid4().hex[:10]}"
            try:
                game = self.instances.game_dir(instance["id"])
                staged = self.stage_overrides(entry["path"], pack["overrides"], stage, task, (0.02, 0.12))
                self.merge_overrides(instance["id"], staged)
                self.applier.apply(instance["id"], _plans(items), task, span=(0.12, 0.97))
                write_record(game, pack=pack, origin=entry["origin"], items=items, overrides=staged, chosen=chosen, loader_version=version)
                task.update(1.0, f"Installed {pack['name']}")
                if self.audit is not None:
                    self.audit.record("import", kind="modpack", label=pack["name"], instance=instance["id"], files=len(items) + len(staged),
                                      source=entry["origin"].get("source", "file"))
                return {"instance_id": instance["id"]}
            except BaseException:
                try:
                    self.instances.delete(instance["id"])
                except Exception:  # noqa: BLE001
                    log.warning("Could not remove the unfinished instance %s", instance["id"])
                raise
            finally:
                shutil.rmtree(stage, ignore_errors=True)
                self.files.drop(handle)
        return instance, run

    # --- installed pack ---
    def info(self, instance_id: str) -> dict | None:
        self.instances.get(instance_id)
        return view(read_record(self.instances.game_dir(instance_id)))
