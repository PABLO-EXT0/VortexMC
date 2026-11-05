"""The whole path with a fake compiler: mismatch, build, cache, cancel, failure, launch."""
import json
import os
import sys
import time

import pytest

import nativefx as fx
from nativefx_api import add_mod, build, hz, layout, make, token_for, wait  # noqa: F401
from test_horizon import Done
from vortexmc.services.horizon import HorizonSetup
from vortexmc.services.horizon_store import ModStore

posix = pytest.mark.skipif(sys.platform == "win32", reason="the fake tools are shebang scripts")


# --- mismatches ---
def test_mismatch_stops_review_and_is_reported(hz):
    iid = make(hz)
    add_mod(hz, iid, "zoom", horizon=fx.A)
    add_mod(hz, iid, "hud", horizon=fx.B)
    view = hz.api.horizon_native_view(iid)["data"]
    assert view["status"]["state"] == "mismatch" and len(view["status"]["groups"]) == 2
    reply = hz.api.horizon_native_review(iid)
    assert reply["error"]["code"] == "commit_mismatch" and "hud" in reply["error"]["message"]
    hz.api.horizon_native_toggle(iid, "horizon-native-mods/hud.hnmod", False)
    assert hz.api.horizon_native_review(iid)["ok"]


def test_health_reports_the_mismatch(hz):
    iid = make(hz)
    add_mod(hz, iid, "zoom", horizon=fx.A)
    add_mod(hz, iid, "hud", horizon=fx.B)
    findings = hz.game.health.check(iid, announce=False)["findings"]
    found = [f for f in findings if f["rule_id"] == "horizon_native_commits"]
    assert found and found[0]["severity"] == "red" and "hud" in found[0]["detail"]


# --- building ---
@posix
def test_a_build_installs_a_separate_version_and_leaves_the_base_alone(hz):
    iid = make(hz)
    add_mod(hz, iid)
    client = hz.game.horizon.program(hz.base["id"], "horizon-client")
    before = client.read_bytes()
    done = build(hz, iid)
    assert done["state"] == "done", done
    version = done["result"]["version"]
    folder = layout(hz).versions / version
    assert version.startswith(f"native-{fx.A[:7]}-") and b"modded" in (folder / "horizon-client").read_bytes()
    assert (folder / "horizon-server").is_file() and not (folder / "vortexmc-build.json").exists()
    record = json.loads((folder / "native-mods.json").read_text())
    assert record["horizon"] == fx.A and record["rust"] == "1.99.1" and record["mods"][0]["id"] == "zoom" and record["base"] == hz.base["id"]
    assert client.read_bytes() == before
    assert hz.api.horizon_native_view(iid)["data"]["status"]["state"] == "up_to_date"
    assert (layout(hz).stage / "applied.txt").read_text() == "zoom"


@posix
def test_tools_get_a_scrubbed_environment_and_no_network_when_compiling(hz, monkeypatch):
    monkeypatch.setenv("GITHUB_TOKEN", "ghp_secret")
    monkeypatch.setenv("VORTEX_CF_API_KEY", "k")
    iid = make(hz)
    add_mod(hz, iid)
    build(hz, iid)
    runs = [json.loads(ln) for ln in (layout(hz).root / "tools.log").read_text().splitlines()]
    assert all("GITHUB_TOKEN" not in r["env"] and "VORTEX_CF_API_KEY" not in r["env"] for r in runs)
    assert all(r["env"]["HOME"].endswith("home") for r in runs)
    compile_run = next(r for r in runs if r["args"][0] == "build")
    assert compile_run["env"]["CARGO_NET_OFFLINE"] == "true" and "--offline" in compile_run["args"] and "--locked" in compile_run["args"]


@posix
def test_unchanged_set_skips_the_build(hz):
    iid = make(hz)
    add_mod(hz, iid)
    build(hz, iid)
    log_size = (layout(hz).root / "tools.log").stat().st_size
    data = hz.api.horizon_native_review(iid)["data"]
    assert data["case"] == "up_to_date"
    assert build(hz, iid)["state"] == "done"
    assert (layout(hz).root / "tools.log").stat().st_size == log_size


@posix
def test_hook_mods_build_on_the_games_commit(hz):
    iid = make(hz)
    add_mod(hz, iid, horizon=fx.B, hooks=1)
    done = build(hz, iid)
    assert done["result"]["version"].startswith(f"native-{fx.A[:7]}-")
    assert fx.A in (layout(hz).incoming / "zoom/horizon-mixin.toml").read_text()


@posix
def test_failure_keeps_the_base_and_says_why(hz):
    iid = make(hz)
    add_mod(hz, iid)
    layout(hz).root.mkdir(parents=True, exist_ok=True)
    (layout(hz).root / "fake-mode").write_text("fail")
    done = build(hz, iid)
    assert done["state"] == "error" and "mismatched types" in done["error"]
    view = hz.api.horizon_native_view(iid)["data"]
    assert view["status"]["state"] == "failed" and "mismatched" in view["status"]["error"]
    assert not list(layout(hz).versions.glob("*")) if layout(hz).versions.exists() else True
    lines = hz.api.horizon_native_log(iid)["data"]["lines"]
    assert any("mismatched types" in ln for ln in lines)
    hz.api.horizon_native_toggle(iid, "horizon-native-mods/zoom.hnmod", False)
    assert hz.game.horizon_native.client_for(hz.game.instances.get(iid)) is None   # the base plays


@posix
def test_cancel_kills_the_whole_tree(hz):
    iid = make(hz)
    add_mod(hz, iid)
    layout(hz).root.mkdir(parents=True, exist_ok=True)
    (layout(hz).root / "fake-mode").write_text("hang")
    started = hz.api.horizon_native_build(iid, token_for(hz, iid))["data"]
    end = time.time() + 15
    marker = layout(hz).root / "hanging"
    while not marker.exists() and time.time() < end:
        time.sleep(0.05)
    assert marker.exists()
    child = int((layout(hz).root / "child.pid").read_text())
    hz.ctx.tasks.cancel(started["id"])
    done = wait(hz, started)
    assert done["state"] == "cancelled"
    time.sleep(0.2)
    alive = True
    try:
        os.kill(child, 0)
        alive = open(f"/proc/{child}/stat").read().split()[2] != "Z"
    except (ProcessLookupError, FileNotFoundError):
        alive = False
    assert not alive


@posix
def test_a_file_swapped_after_the_check_is_refused(hz):
    iid = make(hz)
    info = add_mod(hz, iid)
    plan, base = hz.native._plan(hz.game.instances.get(iid), hz.native.store(iid))
    fx.hnmod(hz.game.instances.folder(iid) / "horizon-native-mods/zoom.hnmod", extra={"mixins/zoom/evil.rs": "fn evil() {}"})
    with pytest.raises(Exception, match="changed after you confirmed"):
        hz.native.builder.take_mods(plan)
    assert plan.mods[0]["sha256"] == info.sha256


@posix
def test_old_builds_are_pruned_but_played_ones_stay(hz):
    root = layout(hz).versions
    for i in range(6):
        d = root / f"native-aaaaaaa-00000000000{i}"
        d.mkdir(parents=True)
        (d / ".installed").write_text("")
        os.utime(d / ".installed", (1000 + i, 1000 + i))
    keep = "native-aaaaaaa-000000000000"
    hz.native.builder.prune({keep})
    assert sorted(p.name[-1] for p in root.iterdir()) == ["0", "3", "4", "5"]


# --- launching ---
@posix
def test_launch_plays_the_modded_game_with_the_bases_resources(hz):
    iid = make(hz)
    add_mod(hz, iid)
    version = build(hz, iid)["result"]["version"]
    instance = hz.game.instances.get(iid)
    game_dir = hz.game.instances.folder(iid)
    plan = hz.game.horizon.plan(instance, {"name": "Alex"}, game_dir)
    assert plan.command[0] == str(layout(hz).versions / version / "horizon-client")
    assert plan.command[plan.command.index("--resources") + 1] == str(hz.game.horizon.prepared_dir(hz.base["id"]))


@posix
def test_a_changed_set_never_runs_the_old_build(hz):
    iid = make(hz)
    add_mod(hz, iid)
    build(hz, iid)
    add_mod(hz, iid, mod_id="hud")
    instance = hz.game.instances.get(iid)
    with pytest.raises(HorizonSetup, match="changed since"):
        hz.game.horizon.require_prepared(instance)
    hz.api.horizon_native_toggle(iid, "horizon-native-mods/hud.hnmod", False)
    assert hz.native.client_for(instance)[0].name == "horizon-client"
    hz.api.horizon_native_toggle(iid, "horizon-native-mods/zoom.hnmod", False)
    plan = hz.game.horizon.plan(instance, {"name": "Alex"}, hz.game.instances.folder(iid))
    assert plan.command[0] == str(hz.game.horizon.program(hz.base["id"], "horizon-client"))


@posix
def test_forged_state_cannot_point_a_launch_elsewhere(hz):
    iid = make(hz)
    add_mod(hz, iid)
    folder = hz.game.instances.folder(iid)
    (folder / ".vortex").mkdir(exist_ok=True)
    for name in ("../../evil", "native-aaaaaaa-000000000000", "/bin/sh"):
        (folder / ".vortex/horizon-native.json").write_text(json.dumps({"version": name}))
        with pytest.raises(HorizonSetup):
            hz.native.client_for(hz.game.instances.get(iid))


def test_a_revoked_mod_is_turned_off_at_launch(hz):
    iid = make(hz)
    info = add_mod(hz, iid)
    hz.native.registry.index = lambda refresh=True: {"schema": 1, "projects": [], "revoked": [{"id": "zoom", "sha256": info.sha256, "reason": "Harmful."}]}
    with pytest.raises(HorizonSetup, match="Harmful"):
        hz.native.client_for(hz.game.instances.get(iid))
    assert ModStore(hz.game.instances.folder(iid)).enabled_native() == []


# --- bridge argument checks ---
def test_non_horizon_instances_are_refused(hz):
    other = hz.game.instances.create("V", "1.21")["id"]
    assert not hz.api.horizon_native_view(other)["ok"]
    assert not hz.api.horizon_native_review(other)["ok"]


@pytest.mark.parametrize("name", ["../../evil.hnmod", "a.exe", "a.jar", "/etc/x.hnmod"])
def test_dropped_files_are_checked(hz, name):
    iid = make(hz)
    reply = hz.api.horizon_native_add_dropped(iid, name, "AAAA")
    assert not reply["ok"]
    assert not list(hz.game.instances.folder(iid).glob("*.hnmod"))


def test_a_dropped_file_installs(hz):
    import base64
    iid = make(hz)
    raw = fx.hnmod(hz.tmp / "z.hnmod").read_bytes()
    reply = hz.api.horizon_native_add_dropped(iid, "z.hnmod", base64.b64encode(raw).decode())
    assert reply["ok"] and reply["data"]["id"] == "zoom"
    assert hz.api.horizon_native_view(iid)["data"]["mods"][0]["enabled"]


def test_toggle_and_remove_go_through_checks(hz):
    iid = make(hz)
    add_mod(hz, iid)
    assert not hz.api.horizon_native_toggle(iid, "../instance.json", True)["ok"]
    assert not hz.api.horizon_native_toggle(iid, "horizon-native-mods/zoom.hnmod", "yes")["ok"]
    assert not hz.api.horizon_native_remove(iid, "../../instance.json")["ok"]
    assert hz.api.horizon_native_remove(iid, "horizon-native-mods/zoom.hnmod")["ok"]
    assert hz.api.horizon_native_view(iid)["data"]["mods"] == []


# --- horizon-prepare's progress, the base step of the pipeline ---
@posix
def test_prepare_progress_lines(tmp_path):
    from vortexmc.services.horizon_prepare import run_preparer
    seen = []

    class Rec(Done):
        def update(self, progress=None, message=None, *a):
            seen.append((progress, message))
    program = tmp_path / "prep"
    fx.script(program, 'import json\nprint(json.dumps({"message": "Reading"}))\nprint("noise")\nprint("[1,2]")\nprint(json.dumps({"fraction": 0.5}))\nprint(json.dumps({"fraction": True}))\n')
    run_preparer([str(program)], tmp_path, Rec(), (0.5, 1.0))
    assert (None, "Reading") in seen and any(p == 0.75 for p, _ in seen)
    fx.script(program, 'import json, sys\nprint(json.dumps({"error": "pin mismatch"}))\nsys.exit(1)\n')
    with pytest.raises(Exception, match="pin mismatch"):
        run_preparer([str(program)], tmp_path, Rec(), (0.0, 1.0))
