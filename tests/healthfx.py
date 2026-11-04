"""Shared bits for the compatibility-checker tests: a real GameServices on a temp home, and jar builders."""
import pytest

from test_mods import FORGE, fabric, jar  # noqa: F401
from vortexmc.api import Api


class Rig:
    def __init__(self, ctx, **spec):
        self.api = Api(ctx)
        self.g = self.api._game
        spec = {"loader": "fabric", "loader_version": "0.16.9", **spec}
        self.id = self.g.instances.create("T", spec.pop("mc", "1.21.1"), **spec)["id"]
        self.dir = self.g.instances.game_dir(self.id) / "mods"
        self.dir.mkdir(parents=True, exist_ok=True)

    def put(self, name, data):
        (self.dir / name).write_bytes(data)

    def check(self):
        return self.g.health.check(self.id)

    def rules(self, report=None):
        return {f["rule_id"]: f for f in (report or self.check())["findings"]}


@pytest.fixture
def rig(ctx):
    return Rig(ctx)
