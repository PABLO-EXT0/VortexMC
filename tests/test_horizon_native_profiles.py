"""Build profiles (performance, dev, release) and trying mods made for another Horizon version."""
import json
import sys

import pytest

import nativefx as fx
from nativefx_api import add_mod, build, hz, layout, make, token_for, wait  # noqa: F401
from vortexmc.core.errors import ValidationError
from vortexmc.services import horizon_build as hb
from vortexmc.services import horizon_profiles as hp
from vortexmc.services.horizon_bundle import Native
from vortexmc.services.horizon_trust import fingerprint

posix = pytest.mark.skipif(sys.platform == "win32", reason="the fake tools are shebang scripts")


def two_groups(hz, iid):
    add_mod(hz, iid, "zoom", horizon=fx.A)
    add_mod(hz, iid, "hud", horizon=fx.B)


def run(hz, iid, options):
    review = hz.api.horizon_native_review(iid, options)
    assert review["ok"], review
    data = review["data"]
    token = hz.api.horizon_native_confirm(data["review_id"], data["fingerprint"], True)["data"]
    started = hz.api.horizon_native_build(iid, token, options)
    assert started["ok"], started
    return wait(hz, started["data"]), data


def cargo_runs(hz):
    return [json.loads(ln) for ln in (layout(hz).root / "tools.log").read_text().splitlines()]


# --- pure rules ---
def test_cargo_profile_table():
    assert hp.cargo_for("performance", True) == ("fast", [])
    assert hp.cargo_for("dev", True) == ("fast", ["--config", "profile.fast.package.horizon-client.opt-level=0"])
    assert hp.cargo_for("release", True) == ("release", [])
    assert all(hp.cargo_for(p, False) == ("release", []) for p in hp.PROFILES)   # no [profile.fast] in that revision


def test_old_records_name_the_cargo_profile():
    assert hp.clean_profile("fast") == "performance" and hp.clean_profile("release") == "release" and hp.clean_profile("turbo") == ""


@pytest.mark.parametrize("bad", ["dev", {"profile": "turbo"}, {"strategy": "force"}, {"isolate": "yes"}, {"flags": ["-x"]}, {"profile": ["dev"]}])
def test_options_refuse_anything_else(bad):
    with pytest.raises(ValidationError):
        hp.Options.read(bad)


def test_options_read():
    assert hp.Options.read(None) == hp.Options()
    assert hp.Options.read({"profile": "dev", "strategy": "newest", "isolate": True}) == hp.Options("dev", "newest", True)
    assert hp.Options.read({}).with_profile("release").profile == "release" and hp.Options("dev").with_profile("release").profile == "dev"


def native(i, horizon, hooks=None):
    return Native(id=i, version="1", game="26.3", horizon=horizon, mixins=fx.MIX, hooks=hooks)


def test_strategies_pick_a_commit():
    mods = [native("a", fx.A), native("b", fx.B)]
    base = lambda: "c" * 40
    dates = {fx.A: "2026-01-01", fx.B: "2026-03-01"}
    with pytest.raises(hb.CommitMismatch):
        hb.resolve_commit(mods, base)
    assert hb.resolve_commit(mods, base, "newest", dates.get) == fx.B
    assert hb.resolve_commit(mods, base, "base", dates.get) == "c" * 40
    assert hb.resolve_commit([mods[0]], base, "newest", dates.get) == fx.A
    assert [f["id"] for f in hb.foreign_mods(mods, fx.B)] == ["a"]
    assert hb.foreign_mods([native("h", fx.A, hooks=1)], fx.B) == []


def test_culprits_prefer_named_mods_then_the_ones_off_their_pin():
    mods = [{"id": "zoom"}, {"id": "hud"}, {"id": "map"}]
    assert hp.culprits("error --> mixins/hud/hook.rs:1", mods, {"zoom"}) == [{"id": "hud", "reason": "stopped"}]
    assert hp.culprits("error in game/hud.rs", mods, {"zoom"}) == [{"id": "zoom", "reason": "other_version"}]
    assert hp.culprits("error in game/hud.rs", mods, set()) == []
    assert hp.culprits("x", [{"id": "zoom"}], {"zoom"}) == []   # never every mod


def test_how_it_was_asked_is_in_the_fingerprint():
    rows = [{"id": "zoom", "version": "1", "sha256": "a", "signature": "unsigned", "source": "local"}]
    base = fingerprint(rows, fx.A, fx.MIX, "1.99.1")
    assert fingerprint(rows, fx.A, fx.MIX, "1.99.1", "performance||0") != fingerprint(rows, fx.A, fx.MIX, "1.99.1", "performance|newest|0")
    assert fingerprint(rows, fx.A, fx.MIX, "1.99.1", "dev||0") != fingerprint(rows, fx.A, fx.MIX, "1.99.1", "release||0")
    assert base == fingerprint(rows, fx.A, fx.MIX, "1.99.1")


# --- profiles through the app ---
@posix
@pytest.mark.parametrize("profile,folder,config", [("performance", "fast", False), ("dev", "fast", True), ("release", "release", False)])
def test_each_profile_compiles_its_own_way(hz, profile, folder, config):
    iid = make(hz)
    add_mod(hz, iid)
    done, _ = run(hz, iid, {"profile": profile})
    assert done["state"] == "done", done
    compile_run = next(r for r in cargo_runs(hz) if r["args"][0] == "build")
    args = compile_run["args"]
    assert args[args.index("--profile") + 1] == folder
    assert ("profile.fast.package.horizon-client.opt-level=0" in args) is config
    record = json.loads((layout(hz).versions / done["result"]["version"] / "native-mods.json").read_text())
    assert record["profile"] == profile and record["cargo_profile"] == folder and isinstance(record["seconds"], int) and record["first"] is True
    status = hz.api.horizon_native_view(iid)["data"]
    assert status["status"]["state"] == "up_to_date" and status["profile"] == profile    # a build made on purpose becomes the saved choice


@posix
def test_picking_a_profile_asks_for_a_rebuild_and_back_again_needs_none(hz):
    iid = make(hz)
    add_mod(hz, iid)
    first = build(hz, iid)["result"]["version"]
    assert hz.api.horizon_native_view(iid)["data"]["status"]["state"] == "up_to_date"
    assert hz.api.horizon_native_set_profile(iid, "dev")["data"] == {"profile": "dev", "ready": False}
    view = hz.api.horizon_native_view(iid)["data"]
    assert view["profile"] == "dev" and view["status"]["state"] == "needs_rebuild" and view["status"]["why"] == "profile"
    second = run(hz, iid, None)[0]["result"]["version"]
    assert second != first and hz.api.horizon_native_view(iid)["data"]["status"]["state"] == "up_to_date"
    assert hz.api.horizon_native_set_profile(iid, "performance")["data"]["ready"] is True    # that game is still here
    assert hz.api.horizon_native_view(iid)["data"]["status"]["state"] == "up_to_date"
    assert hz.native.client_for(hz.game.instances.get(iid))[0].parent.name == first


def test_set_profile_is_checked(hz):
    iid = make(hz)
    for bad in ("turbo", "", None, ["dev"], "--config=x"):
        assert not hz.api.horizon_native_set_profile(iid, bad)["ok"]
    assert hz.api.horizon_native_set_profile(iid, "release")["ok"]
    nightly = hz.game.instances.create("N", "26.3", kind="horizon", channel="nightly")["id"]
    assert not hz.api.horizon_native_set_profile(nightly, "dev")["ok"]


def test_a_review_for_one_profile_does_not_start_another(hz):
    iid = make(hz)
    add_mod(hz, iid)
    token = token_for(hz, iid)
    reply = hz.api.horizon_native_build(iid, token, {"profile": "release"})
    assert not reply["ok"] and reply["error"]["code"] == "trust_required"


# --- trying mods made for another Horizon ---
def test_mismatch_is_still_refused_by_default(hz):
    iid = make(hz)
    two_groups(hz, iid)
    assert hz.api.horizon_native_review(iid)["error"]["code"] == "commit_mismatch"
    assert hz.api.horizon_native_view(iid)["data"]["status"]["state"] == "mismatch"


@posix
def test_try_anyway_builds_every_mod_on_the_newest_commit(hz):
    hz.native.commit_of = lambda repo, ref: {"sha": ref, "commit": {"committer": {"date": "2026-01-01T00:00:00Z" if ref == fx.A else "2026-06-01T00:00:00Z"}}}
    iid = make(hz)
    two_groups(hz, iid)
    review = hz.api.horizon_native_review(iid, {"strategy": "newest"})["data"]
    assert review["commit"] == fx.B[:7] and review["foreign"] == [{"id": "zoom", "commit": fx.A[:7]}] and "tested" in review["try_warning"]
    done, _ = run(hz, iid, {"strategy": "newest"})
    assert done["state"] == "done", done
    assert fx.B in (layout(hz).incoming / "zoom/horizon-mixin.toml").read_text()      # repinned, as upstream does
    view = hz.api.horizon_native_view(iid)["data"]["status"]
    assert view["state"] == "up_to_date" and view["strategy"] == "newest" and view["foreign"] == [{"id": "zoom", "commit": fx.A[:7]}]
    assert hz.native.client_for(hz.game.instances.get(iid))[0].is_file()
    assert not [f for f in hz.game.health.check(iid, announce=False)["findings"] if f["rule_id"] == "horizon_native_commits"]


@posix
def test_the_yes_is_for_that_strategy_only(hz):
    iid = make(hz)
    two_groups(hz, iid)
    hz.native.commit_of = lambda repo, ref: {"sha": ref if len(ref) == 40 else "d" * 40, "commit": {"committer": {"date": "2026-01-01T00:00:00Z"}}}
    review = hz.api.horizon_native_review(iid, {"strategy": "newest"})["data"]
    token = hz.api.horizon_native_confirm(review["review_id"], review["fingerprint"], True)["data"]
    assert hz.api.horizon_native_build(iid, token, {"strategy": "base"})["error"]["code"] == "trust_required"
    assert not hz.api.horizon_native_review(iid, {"strategy": "force"})["ok"]


@posix
def test_base_strategy_builds_on_the_instances_horizon(hz):
    base_sha = "d" * 40
    hz.native.commit_of = lambda repo, ref: {"sha": base_sha if ref != fx.A and ref != fx.B else ref, "commit": {"committer": {"date": "2026-01-01T00:00:00Z"}}}
    iid = make(hz)
    add_mod(hz, iid, "zoom", horizon=fx.A)
    review = hz.api.horizon_native_review(iid, {"strategy": "base"})["data"]
    assert review["commit"] == base_sha[:7] and review["foreign"] == [{"id": "zoom", "commit": fx.A[:7]}]


@posix
def test_a_mod_that_stops_the_build_is_left_out(hz):
    hz.native.commit_of = lambda repo, ref: {"sha": ref, "commit": {"committer": {"date": "2026-01-01T00:00:00Z" if ref == fx.A else "2026-06-01T00:00:00Z"}}}
    iid = make(hz)
    two_groups(hz, iid)
    layout(hz).root.mkdir(parents=True, exist_ok=True)
    (layout(hz).root / "fake-mode").write_text("fail-if-applied:zoom")
    done, _ = run(hz, iid, {"strategy": "newest", "isolate": True})
    assert done["state"] == "done", done
    assert (layout(hz).stage / "applied.txt").read_text() == "hud"
    status = hz.api.horizon_native_view(iid)["data"]["status"]
    assert status["state"] == "up_to_date" and status["left_out"] == [{"id": "zoom", "reason": "other_version"}]
    record = json.loads((layout(hz).versions / done["result"]["version"] / "native-mods.json").read_text())
    assert [m["id"] for m in record["mods"]] == ["hud"] and [m["id"] for m in record["left_out"]] == ["zoom"]
    assert any("Leaving out zoom" in ln for ln in hz.api.horizon_native_log(iid)["data"]["lines"])
    assert hz.native.client_for(hz.game.instances.get(iid))[0].is_file()


@posix
def test_without_the_option_a_failure_is_just_a_failure(hz):
    hz.native.commit_of = lambda repo, ref: {"sha": ref, "commit": {"committer": {"date": "2026-01-01T00:00:00Z"}}}
    iid = make(hz)
    two_groups(hz, iid)
    layout(hz).root.mkdir(parents=True, exist_ok=True)
    (layout(hz).root / "fake-mode").write_text("fail-if-applied:zoom")
    done, _ = run(hz, iid, {"strategy": "newest"})
    assert done["state"] == "error" and "no method" in done["error"]
    assert hz.api.horizon_native_view(iid)["data"]["status"]["state"] == "mismatch"


@posix
def test_a_named_mod_is_left_out_even_on_one_commit(hz):
    iid = make(hz)
    add_mod(hz, iid, "zoom")
    add_mod(hz, iid, "hud")
    layout(hz).root.mkdir(parents=True, exist_ok=True)
    (layout(hz).root / "fake-mode").write_text("fail-if-applied:hud")
    done, _ = run(hz, iid, {"isolate": True})
    status = hz.api.horizon_native_view(iid)["data"]["status"]
    assert done["state"] == "done" and status["left_out"] == [{"id": "hud", "reason": "stopped"}]


@posix
def test_when_nothing_is_left_the_build_fails(hz):
    iid = make(hz)
    add_mod(hz, iid, "zoom")
    layout(hz).root.mkdir(parents=True, exist_ok=True)
    (layout(hz).root / "fake-mode").write_text("fail-if-applied:zoom")
    done, _ = run(hz, iid, {"isolate": True})
    assert done["state"] == "error" and not list(layout(hz).versions.glob("native-*"))


# --- GitHub's API being down ---
def test_pin_options_are_checked():
    assert hp.Options.read({"strategy": "pin", "commit": fx.A[:7]}).commit == fx.A[:7]
    for bad in ({"strategy": "pin"}, {"strategy": "pin", "commit": "zzzzzzz"}, {"strategy": "pin", "commit": "abc"}, {"strategy": "newest", "commit": fx.A[:7]}):
        with pytest.raises(ValidationError):
            hp.Options.read(bad)


def test_pin_picks_one_of_the_pins_without_dates():
    mods = [native("a", fx.A), native("b", fx.B)]
    assert hb.resolve_commit(mods, lambda: "c" * 40, "pin", None, fx.B[:7]) == fx.B
    for pick in ("ccccccc", ""):
        with pytest.raises(Exception, match="not one the mods pin"):
            hb.resolve_commit(mods, lambda: "c" * 40, "pin", None, pick)


@posix
def test_building_on_a_group_needs_no_github(hz):
    from vortexmc.core.errors import VortexError

    def down(repo, ref):
        raise VortexError("Could not reach api.github.com: server replied 503")
    hz.native.commit_of = down
    hz.native.LOOKUP_PAUSE = 0
    iid = make(hz)
    two_groups(hz, iid)
    done, review = run(hz, iid, {"strategy": "pin", "commit": fx.B[:7], "isolate": True})
    assert done["state"] == "done", done
    assert review["commit"] == fx.B[:7] and review["foreign"] == [{"id": "zoom", "commit": fx.A[:7]}]


def test_a_busy_github_is_retried_then_explained(hz, monkeypatch):
    from vortexmc.core.errors import VortexError
    import vortexmc.services.horizon_native as hn
    monkeypatch.setattr(hn, "LOOKUP_PAUSE", 0)
    calls = []

    def flaky(repo, ref):
        calls.append(ref)
        if len(calls) < 3:
            raise VortexError("Could not reach api.github.com: server replied 503")
        return {"sha": "d" * 40, "commit": {"committer": {"date": "2026-01-01T00:00:00Z"}}}
    hz.native.commit_of = flaky
    assert hz.native._commit_fact("horizon-rust/horizon", "abc1234")["sha"] == "d" * 40 and len(calls) == 3
    hz.native.commit_of = lambda r, ref: (_ for _ in ()).throw(VortexError("server replied 503"))
    with pytest.raises(VortexError, match="busy or not reachable.*build on one of the mods"):
        hz.native._commit_fact("horizon-rust/horizon", "fffffff")
