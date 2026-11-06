"""Shared bits for the P10 tests: a fake clock, a fake task, worlds on disk and the services wired with fakes."""
import gzip
import json
import zipfile

import pytest

from vortexmc.core import nbt
from vortexmc.core.audit import AuditLog
from vortexmc.core.errors import TaskCancelled
from vortexmc.core.paths import Paths
from vortexmc.services.backups import Backups
from vortexmc.services.instances import Instances
from vortexmc.services.world_transfer import WorldTransfer
from vortexmc.services.world_trash import WorldTrash
from vortexmc.services.worlds import Worlds

DAY = 86400.0
T0 = 1_800_000_000.0


class Clock:
    def __init__(self, t=T0):
        self.t = t

    def __call__(self):
        return self.t

    def advance(self, seconds):
        self.t += seconds


class Task:
    def __init__(self, cancel_after=None):
        self.n, self.cancel_after, self.public, self.cancelled = 0, cancel_after, None, False
        self.messages = []

    def update(self, progress=None, message=None, step=None):
        if message:
            self.messages.append(message)

    def check_cancelled(self):
        self.n += 1
        if self.cancel_after is not None and self.n > self.cancel_after:
            self.cancelled = True
            raise TaskCancelled("Cancelled")


def level(title="My World", version="1.21.4", data_version=4189, modded=False):
    data = {"LevelName": title, "LastPlayed": nbt.Long(1_700_000_000_000), "GameType": 0,
            "DataVersion": data_version, "Version": {"Name": version, "Id": data_version}}
    if modded:
        data["WasModded"] = nbt.Byte(1)
    return gzip.compress(nbt.dumps("", {"Data": data}))


def client_jar(path, world_version):
    path.parent.mkdir(parents=True, exist_ok=True)
    with zipfile.ZipFile(path, "w") as zf:
        zf.writestr("version.json", json.dumps({"id": "x", "world_version": world_version}))
    return path


class Env:
    def __init__(self, tmp_path, keep_days=7, max_gb=50, same_volume=True, free=1 << 40):
        self.paths = Paths(tmp_path / "home")
        self.paths.ensure()
        self.cfg = {"keep_days": keep_days, "max_gb": max_gb}
        self.clock = Clock()
        self.audit = AuditLog(self.paths.audit_file)
        self.active = set()
        self.same = same_volume
        self.free = free
        self.notices = []
        self.jars = {}
        self.instances = Instances(self.paths.instances_dir)
        self.worlds = Worlds(self.instances, lambda i: i in self.active)
        self.backups = Backups(self.paths, self.instances, self.worlds, lambda i: i in self.active)
        self.trash = WorldTrash(self.paths, self.instances, self.audit, lambda: self.cfg, None,
                                lambda i: i in self.active, self.clock, lambda a, b: self.same)
        self.trash.notify = lambda title, body, tone, key: self.notices.append((title, tone, key))
        self.transfer = WorldTransfer(self.instances, self.worlds, self.trash, self.backups, self.audit,
                                      lambda i: i in self.active, self.jar_of, lambda a, b: self.same,
                                      lambda p: self.free, self.clock)
        self.a = self.instances.create("Alpha", "1.21.4")
        self.b = self.instances.create("Beta", "1.21.4")

    def jar_of(self, mc):
        return self.jars.get(mc, self.paths.root / "nojar" / f"{mc}.jar")

    def saves(self, inst):
        return self.instances.game_dir(inst["id"]) / "saves"

    def world(self, inst, folder="World1", size=5000, **kw):
        w = self.saves(inst) / folder
        (w / "region").mkdir(parents=True)
        (w / "level.dat").write_bytes(level(**kw))
        (w / "region" / "r.0.0.mca").write_bytes(b"\x01" * size)
        (w / "session.lock").write_bytes(b"x")
        return w


@pytest.fixture
def env(tmp_path):
    return Env(tmp_path)
