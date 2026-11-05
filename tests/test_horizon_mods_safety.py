"""M19a: Horizon Safe mode, .hpack review and export, health rules with their fixes, the trust gate, config files."""
import base64
import inspect
import json
import zipfile

import pytest

import nativefx as fx
from horizonmodsfx import fake_fetch, fx_versions, index, project, published, store_of
from nativefx_api import add_mod, build, hz, make, wait  # noqa: F401  (hz is a fixture)
from vortexmc.services.horizon_compat import check
from vortexmc.services.horizon_store import read_enabled, set_enabled
from vortexmc.services.horizon_trust import TrustRequired


# --- Safe mode ---
def test_safe_mode_restores_after_the_run_and_after_a_crash(hz):
    iid = make(hz)
    add_mod(hz, iid, "aaa")
    store = store_of(hz, iid)
    text = store.game_dir / "horizon-mods.txt"
    text.write_text("keep:me\n" + text.read_text())
    safe = hz.game.safe_mode
    assert safe.begin(iid) == {"disabled": 1} and safe.active(iid)
    assert read_enabled(store.game_dir) == set() and "keep:me" in text.read_text()
    assert hz.native.client_for(hz.game.instances.get(iid)) is None       # plays the plain base build
    assert hz.game.horizon_mods.rows(hz.game.instances.get(iid), store)[0]["id"] == "aaa"     # files untouched
    safe.begin(iid)   # twice: nothing is lost
    safe.recover_all()    # as after a launcher crash
    assert not safe.active(iid) and read_enabled(store.game_dir) == {"aaa"} and "keep:me" in text.read_text()


def test_safe_mode_record_is_not_trusted(hz):
    iid = make(hz)
    safe = hz.game.safe_mode
    safe._record(iid).write_text(json.dumps({"horizon": True, "mods": ["ok_mod", "../evil", 5]}))
    assert safe.restore(iid) == 1 and read_enabled(store_of(hz, iid).game_dir) == {"ok_mod"}


# --- .hpack ---
def pack_file(path, mods, extra=None):
    lines = ['format = 1', 'id = "cozy"', 'name = "Cozy"', 'version = "1.0.0"', 'game = "26.3"', ""]
    for m in mods:
        lines += ["[[mods]]", f'id = "{m[0]}"', f'version = "{m[1]}"', f'sha256 = "{m[2]}"', ""]
    with zipfile.ZipFile(path, "w") as zf:
        zf.writestr("horizon-modpack.toml", "\n".join(lines))
        for name, body in (extra or {}).items():
            zf.writestr(name, body)
    return path


def test_pack_review_then_install(hz):
    iid = make(hz)
    mod = fx.hnmod(hz.tmp / "a.hnmod", mod_id="aaa")
    entry, files = project(hz, "aaa", [("1.0.0", mod)])
    index(hz, [entry])
    fake_fetch(hz, files)
    sha = entry["versions"][0]["file"]["sha256"]
    raw = pack_file(hz.tmp / "cozy.hpack", [("aaa", "1.0.0", sha), ("gone", "1", "0" * 64)], {"overrides/options.txt": "fov:90\n"}).read_bytes()
    reply = hz.api.horizon_native_add_dropped(iid, "cozy.hpack", base64.b64encode(raw).decode())
    review = reply["data"]["review"]
    assert store_of(hz, iid).rows() == []                 # nothing happened yet
    assert review["files"] == 1 and review["skipped"][0]["title"] == "gone" and review["program_count"] == 0
    assert "native" in review["problems"][0]["message"] and review["hosts"] == ["github.com"]
    assert not hz.api.horizon_pack_install(iid, review["handle"], False)["ok"]
    assert not hz.api.horizon_pack_install(make(hz, "Other"), review["handle"], True)["ok"]     # a handle is for one instance
    assert wait(hz, hz.api.horizon_pack_install(iid, review["handle"], True)["data"])["state"] == "error"   # the missing mod stops all of it
    assert store_of(hz, iid).rows() == []


def test_pack_with_a_forbidden_override_is_refused(hz):
    iid = make(hz)
    raw = pack_file(hz.tmp / "bad.hpack", [], {"overrides/game.exe": b"MZ"}).read_bytes()
    assert not hz.api.horizon_native_add_dropped(iid, "bad.hpack", base64.b64encode(raw).decode())["ok"]


def test_export_lists_only_registry_files_and_reads_back(hz):
    iid = make(hz)
    published(hz, iid)
    add_mod(hz, iid, "handmade", mixins=fx.MIX)
    plan = hz.api.horizon_pack_export_plan(iid)["data"]
    assert [m["id"] for m in plan["mods"]] == ["zoom"] and [m["id"] for m in plan["left_out"]] == ["handmade"]
    (store_of(hz, iid).game_dir / "options.txt").write_text("fov:90\n")
    done = hz.api.horizon_pack_export(iid, "1.0.0", True)["data"]
    path = hz.ctx.paths.exports_dir / done["file"]
    with zipfile.ZipFile(path) as zf:
        assert "overrides/options.txt" in zf.namelist()
    assert done["left_out"] == ["handmade"]
    assert not hz.api.horizon_pack_export(iid, "../x", False)["ok"]


# --- health ---
def findings(hz, iid):
    return {f["rule_id"]: f for f in hz.api.check_health(iid)["data"]["findings"]}


def test_stale_build_is_red_and_its_fix_cannot_build(hz):
    iid = make(hz)
    add_mod(hz, iid, "aaa")
    found = findings(hz, iid)
    stale = found["horizon_stale_build"]
    assert stale["severity"] == "red" and stale["fixes"][0]["type"] == "horizon_prepare"
    res = hz.api.fix_health_issue(iid, stale["id"], 0)
    assert res["ok"] and res["data"]["route"].endswith("tab=mods") and not list(fx_versions(hz))


def test_launch_is_gated_for_horizon(hz):
    iid = make(hz)
    add_mod(hz, iid, "aaa")
    hz.api.add_offline_account("Pablo")
    reply = hz.api.launch_instance(iid)
    assert reply["error"]["code"] == "launch_blocked", reply
    assert reply["error"]["details"]["type"] == "horizon"


def test_unsigned_native_and_its_fix_with_undo(hz):
    iid = make(hz)
    add_mod(hz, iid, "aaa")
    f = findings(hz, iid)["horizon_unsigned_native"]
    assert f["severity"] == "amber"
    res = hz.api.fix_health_issue(iid, f["id"], 0)["data"]
    assert read_enabled(store_of(hz, iid).game_dir) == set() and res["undo"]["kind"] == "horizon_on"


def test_commit_mismatch_offers_turning_the_smaller_group_off(hz):
    iid = make(hz)
    add_mod(hz, iid, "aaa", horizon=fx.A)
    add_mod(hz, iid, "bbb", horizon=fx.A)
    add_mod(hz, iid, "ccc", horizon="c" * 40)
    f = findings(hz, iid)["horizon_native_commits"]
    assert hz.api.fix_health_issue(iid, f["id"], 0)["ok"]
    assert read_enabled(store_of(hz, iid).game_dir) == {"aaa", "bbb"}


def test_duplicate_ids_are_found_and_the_spare_goes_to_the_trash(hz):
    iid = make(hz)
    add_mod(hz, iid, "aaa")
    game = store_of(hz, iid).game_dir
    (game / "horizon-native-mods/copy.hnmod").write_bytes((game / "horizon-native-mods/aaa.hnmod").read_bytes())
    f = findings(hz, iid)["horizon_duplicate_id"]
    assert hz.api.fix_health_issue(iid, f["id"], 0)["ok"]
    assert not (game / "horizon-native-mods/copy.hnmod").exists() and (game / "horizon-native-mods/aaa.hnmod").exists()


def test_missing_pack_member_is_found(hz):
    iid = make(hz)
    store = store_of(hz, iid)
    folder = store.game_dir / "horizon-packs"
    folder.mkdir()
    pack_file(folder / "cozy.hpack", [("gone", "1", "0" * 64)])
    f = findings(hz, iid)["horizon_missing_dep"]
    assert f["fixes"][0]["projects"] == ["gone"] and f["severity"] == "amber"


def test_wrong_game_and_mod_api():
    assert check({"kind": "native", "game": "1.21"}, "26.3")["state"] == "bad"
    assert check({"kind": "content", "api": "9.9"}, "26.3")["state"] == "warn"
    assert check({"kind": "content", "capabilities": ["chat"]}, "26.3")["state"] == "bad"
    assert check({"kind": "native", "horizon": "a" * 40}, "26.3", "abc1234", True)["state"] == "bad"
    assert check({"kind": "native", "horizon": "a" * 40, "hooks": 3}, "26.3")["state"] == "ok"


def test_taken_down_mod_is_red(hz):
    iid = make(hz)
    entry = published(hz, iid)
    sha = store_of(hz, iid).rows()[0]["sha256"]
    index(hz, [entry], [{"id": "zoom", "sha256": sha, "reason": "Bad."}])
    assert findings(hz, iid)["horizon_mod_revoked"]["severity"] == "red"


# --- trust gate ---
def test_no_bridge_path_builds_without_the_token(hz):
    iid = make(hz)
    add_mod(hz, iid, "aaa")
    assert not hz.api.horizon_native_build(iid, "made-up")["ok"]
    data = hz.api.horizon_native_review(iid)["data"]
    assert not hz.api.horizon_native_confirm(data["review_id"], data["fingerprint"], "true")["ok"]
    add_mod(hz, iid, "bbb")      # a set change after the yes needs a new yes
    data = hz.api.horizon_native_review(iid)["data"]
    token = hz.api.horizon_native_confirm(data["review_id"], data["fingerprint"], True)["data"]
    add_mod(hz, iid, "ccc")
    reply = hz.api.horizon_native_build(iid, token)
    assert reply["error"]["code"] == TrustRequired.code and not list(fx_versions(hz))


def test_set_switch_voids_a_token(hz):
    iid = make(hz)
    add_mod(hz, iid, "aaa")
    add_mod(hz, iid, "bbb")
    saved = hz.api.horizon_set_save(iid, "Two")["data"]
    data = hz.api.horizon_native_review(iid)["data"]
    token = hz.api.horizon_native_confirm(data["review_id"], data["fingerprint"], True)["data"]
    set_enabled(store_of(hz, iid).game_dir, "bbb", False)
    assert hz.api.horizon_set_switch(iid, saved["id"])["ok"]
    set_enabled(store_of(hz, iid).game_dir, "aaa", False)
    assert hz.api.horizon_native_build(iid, token)["error"]["code"] == TrustRequired.code


def test_the_new_bridge_module_never_touches_the_builder():
    import vortexmc.api_horizon_mods as module
    text = inspect.getsource(module)
    code = "\n".join(line for line in text.splitlines()[3:])
    assert ".start(" not in code.replace("tasks.start(", "") and "builder" not in code and "gate" not in code


# --- config files ---
@pytest.fixture
def conf(hz):
    iid = make(hz)
    folder = hz.game.instances.game_dir(iid) / "config"
    folder.mkdir(parents=True)
    (folder / "a.json").write_text('{"x": 1}\n')
    return hz, iid, folder


def test_config_edit_backup_undo(conf):
    hz, iid, folder = conf
    assert [c["file"] for c in hz.api.horizon_configs(iid)["data"]] == ["a.json"]
    doc = hz.api.horizon_config_read(iid, "a.json")["data"]
    done = hz.api.horizon_config_write(iid, "a.json", '{"x": 2}\n', doc["sha"])["data"]
    assert '2' in (folder / "a.json").read_text()
    assert not hz.api.horizon_config_write(iid, "a.json", "stale", doc["sha"])["ok"]        # changed since it was opened
    assert hz.api.horizon_config_undo(iid, "a.json", done["backup"])["ok"] and '1' in (folder / "a.json").read_text()


@pytest.mark.parametrize("bad", ["../instance.json", "/etc/passwd", "a\\b.json", "x.exe", ".hidden.json", "a/b/c/d/e.json", 5, None])
def test_config_paths_are_refused(conf, bad):
    hz, iid, _ = conf
    assert not hz.api.horizon_config_read(iid, bad)["ok"] and not hz.api.horizon_config_write(iid, bad, "x", "y")["ok"]


def test_config_caps(conf):
    hz, iid, folder = conf
    (folder / "big.json").write_bytes(b"x" * 300000)
    (folder / "bin.json").write_bytes(b"\xff\xfe\x00")
    rows = {c["file"]: c for c in hz.api.horizon_configs(iid)["data"]}
    assert rows["big.json"]["editable"] is False and not hz.api.horizon_config_read(iid, "big.json")["ok"] and not hz.api.horizon_config_read(iid, "bin.json")["ok"]
    doc = hz.api.horizon_config_read(iid, "a.json")["data"]
    assert not hz.api.horizon_config_write(iid, "a.json", "x" * 300000, doc["sha"])["ok"] and not hz.api.horizon_config_write(iid, "a.json", "a\x00b", doc["sha"])["ok"]


def test_config_refused_while_running(conf):
    hz, iid, _ = conf
    doc = hz.api.horizon_config_read(iid, "a.json")["data"]
    hz.game.horizon_config.is_active = lambda _: True
    assert not hz.api.horizon_config_write(iid, "a.json", "{}", doc["sha"])["ok"]


# --- odds and ends ---
def test_a_dropped_jar_explains_itself(hz):
    iid = make(hz)
    reply = hz.api.horizon_native_add_dropped(iid, "sodium.jar", "AAAA")
    assert not reply["ok"] and "Java mods do not run" in reply["error"]["message"]


def test_rows_carry_what_the_tab_shows(hz):
    iid = make(hz)
    published(hz, iid)
    row = hz.api.horizon_native_view(iid)["data"]["mods"][0]
    assert row["update"]["version"] == "2.0.0" and row["compat"]["state"] == "ok" and row["listed"] and row["size"] > 0
    assert hz.api.horizon_native_view(iid)["data"]["history"] == []


def test_removal_is_audited_and_undoable(hz):
    iid = make(hz)
    add_mod(hz, iid, "aaa")
    item = hz.api.horizon_native_remove(iid, "horizon-native-mods/aaa.hnmod")["data"]
    assert hz.api.restore_trash(item["id"])["ok"]
    assert (store_of(hz, iid).game_dir / "horizon-native-mods/aaa.hnmod").is_file()
    assert any(r.get("action") == "horizon_mod_removed" or r.get("event") == "horizon_mod_removed" for r in hz.game.audit.tail(20))


def test_safe_mode_starts_even_with_a_stale_build(hz):
    iid = make(hz)
    add_mod(hz, iid, "aaa")
    instance = hz.game.instances.get(iid)
    hz.game.horizon.require_prepared(instance, plain=True)     # no refusal, though the mod was never built
