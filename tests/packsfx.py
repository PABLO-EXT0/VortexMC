"""Shared builders for the pack tests: real services around a fake Modrinth, and small pack zips."""
import io
import json
import zipfile
from pathlib import Path

import pytest

from contentfx import j, mver, world  # noqa: F401  (world is a fixture)
from vortexmc.core.audit import AuditLog
from vortexmc.core.events import EventBus
from vortexmc.core.tasks import Task
from vortexmc.services.mod_updates import ModUpdates
from vortexmc.services.mods import Mods
from vortexmc.services.pack_engines import Engines
from vortexmc.services.pack_formats import PackFormats
from vortexmc.services.pack_horizon import HorizonResourcePacks
from vortexmc.services.pack_install import PackInstall
from vortexmc.services.pack_presets import ShaderPresets
from vortexmc.services.pack_scan import PackScan
from vortexmc.services.pack_updates import PackUpdates
from vortexmc.services.packs import Packs
from vortexmc.services.provenance import Provenance
from vortexmc.services.trash import Trash

PNG = bytes.fromhex("89504e470d0a1a0a0000000d49484452000000100000001008060000001ff3ff61") + b"\0" * 40


def pack_zip(meta=None, files=None) -> bytes:
    buf = io.BytesIO()
    with zipfile.ZipFile(buf, "w", zipfile.ZIP_DEFLATED) as z:
        if meta is not False:
            z.writestr("pack.mcmeta", json.dumps(meta if meta is not None else {"pack": {"pack_format": 34, "description": "A pack"}}))
        for name, body in (files or {}).items():
            z.writestr(name, body)
    return buf.getvalue()


def shader_zip(name="shaders/final.fsh") -> bytes:
    return pack_zip(False, {name: "void main() {}"})


def task() -> Task:
    return Task("t", EventBus())


@pytest.fixture
def pk(world, tmp_path):  # noqa: F811
    audit = AuditLog(tmp_path / "audit.log")
    trash = Trash(world.paths, audit, lambda: {"keep_days": 7, "max_mb": 64}, None, lambda i: i in world.active)
    mods = Mods(world.instances, world.content.store, world.content.snapshots, lambda i: i in world.active, trash)
    formats = PackFormats(lambda mc: tmp_path / f"no-jar-{mc}.jar")
    scan = PackScan(world.instances, world.content.store, formats)
    scan.provenance = Provenance(world.instances, world.content.store)
    engines = Engines(world.instances, mods, world.content.clients)
    packs = Packs(scan, engines, ShaderPresets(engines), world.content.store, world.content.snapshots, trash, formats, audit,
                  lambda i: i in world.active, world.instances)
    horizon = HorizonResourcePacks(None, world.instances, world.content.snapshots, packs, audit)
    updates = PackUpdates(world.content, ModUpdates(world.content, mods), packs, horizon)
    install = PackInstall(world.instances, audit, lambda i: i in world.active)
    game = world.instances.game_dir(world.instance["id"])

    def put(folder, name, body):
        path = game / folder / name
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_bytes(body)
        return f"{folder}/{name}"

    return type("P", (), {"w": world, "packs": packs, "scan": scan, "engines": engines, "updates": updates, "install": install, "mods": mods, "trash": trash,
                          "game": game, "iid": world.instance["id"], "put": put, "tmp": tmp_path,
                          "options": lambda: (game / "options.txt").read_text(encoding="utf-8"),
                          "row": lambda pid: next(r for r in packs.view(world.instance["id"])["resource"] if r["id"] == pid)})


def drop(tmp: Path, body: bytes, name="dropped.bin") -> Path:
    path = tmp / name
    path.write_bytes(body)
    return path


def publish_pack(w, pid, kind, body_old, body_new, ext="zip"):
    """Two versions with different file names, each served by id too."""
    h = w.server.base
    names = (f"{pid}-1.{ext}", f"{pid}-2.{ext}")
    versions = [mver("p1", pid, "1.0", date="2026-01-01T00:00:00Z", loaders=("minecraft",) if kind == "resourcepack" else ("iris",), filename=names[0], body=body_old, host=h),
                mver("p2", pid, "2.0", date="2026-03-01T00:00:00Z", loaders=("minecraft",) if kind == "resourcepack" else ("iris",), filename=names[1], body=body_new, host=h)]
    w.server.files[f"/v2/project/{pid}/version"] = j(versions)
    for v in versions:
        w.server.files[f"/v2/version/{v['id']}"] = j(v)
    w.server.files[f"/cdn/{names[0]}"] = body_old
    w.server.files[f"/cdn/{names[1]}"] = body_new
    w.server.files["/v2/projects"] = j([{"id": pid, "title": "Nice pack"}])
