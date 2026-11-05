"""The running app around a fake toolchain, shared by the native-mod test files."""
import time
from types import SimpleNamespace

import pytest

import nativefx as fx
from vortexmc.api import Api
from vortexmc.services.horizon_pipeline import Layout
from vortexmc.services.horizon_store import ModStore


@pytest.fixture
def hz(ctx, tmp_path):
    api = Api(ctx)
    game = api._game
    native = game.horizon_native
    base = fx.base_build(game.horizon)
    game.horizon.check = lambda build: None
    fx.install_fake_toolchain(native)
    native.commit_of = lambda repo, ref: {"sha": fx.A, "commit": {"committer": {"date": "2026-01-01T00:00:00Z"}}}
    native.registry.index = lambda refresh=True: {"schema": 1, "projects": [], "revoked": []}
    return SimpleNamespace(api=api, game=game, native=native, base=base, ctx=ctx, tmp=tmp_path)


def make(hz, name="H"):
    return hz.game.instances.create(name, "26.3", kind="horizon", channel="native")["id"]


def add_mod(hz, iid, mod_id="zoom", **kw):
    path = fx.hnmod(hz.tmp / f"{mod_id}-src.hnmod", mod_id=mod_id, **kw)
    return ModStore(hz.game.instances.folder(iid)).add(path, {"source": "local"})


def wait(hz, task, state=None, limit=20):
    end = time.time() + limit
    while time.time() < end:
        got = hz.ctx.tasks.get(task["id"])
        if got.state != "running":
            return {**got.to_dict(), "result": got.result}
        time.sleep(0.05)
    raise AssertionError("task did not finish")


def token_for(hz, iid):
    review = hz.api.horizon_native_review(iid)
    assert review["ok"], review
    data = review["data"]
    confirmed = hz.api.horizon_native_confirm(data["review_id"], data["fingerprint"], True)
    assert confirmed["ok"], confirmed
    return confirmed["data"]


def build(hz, iid):
    started = hz.api.horizon_native_build(iid, token_for(hz, iid))
    assert started["ok"], started
    return wait(hz, started["data"])


def layout(hz):
    return Layout(hz.native.root)
