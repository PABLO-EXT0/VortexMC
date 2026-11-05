"""Shared bits for the M11 tests: a fake task, a service bundle, an instance, and sample worlds and screenshots."""
import gzip
import struct

import pytest

from vortexmc.core import nbt
from vortexmc.core.errors import TaskCancelled
from vortexmc.services.game import GameServices


class FakeTask:
    def __init__(self, cancel_after=None):
        self.n, self.cancel_after = 0, cancel_after

    def update(self, progress=None, message=None):
        pass

    def check_cancelled(self):
        self.n += 1
        if self.cancel_after is not None and self.n > self.cancel_after:
            raise TaskCancelled("Cancelled")


def level(title="My World", played=1_700_000_000_000, mode=1, hardcore=0, version="1.21.4"):
    return nbt.dumps("", {"Data": {"LevelName": title, "LastPlayed": nbt.Long(played), "GameType": mode, "hardcore": nbt.Byte(hardcore),
                                   "Version": {"Name": version, "Id": 4189}}})


@pytest.fixture
def game(ctx):
    return GameServices(ctx)


@pytest.fixture
def inst(game):
    return game.instances.create("Test", "1.21.4")


def make_world(game, inst, folder="World1", **kw):
    w = game.instances.game_dir(inst["id"]) / "saves" / folder
    (w / "region").mkdir(parents=True)
    (w / "level.dat").write_bytes(gzip.compress(level(**kw)))
    (w / "region" / "r.0.0.mca").write_bytes(b"\x01" * 5000)
    (w / "session.lock").write_bytes(b"x")
    return w


def png(w=16, h=9):
    return b"\x89PNG\r\n\x1a\n" + struct.pack(">I", 13) + b"IHDR" + struct.pack(">II", w, h) + b"\x08\x06\x00\x00\x00" + b"\0" * 8 + b"\0\0\0\0IEND\xaeB`\x82"
