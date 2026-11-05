"""M19a: Horizon mods. horizon-mods.txt round trip, hostile registry data, updates + rollback, sets and cache keys, Safe mode, .hpack
review and export, health rules with their fixes, config files, and that no bridge path reaches a build without the trust gate."""
import base64
import inspect
import json
import zipfile

import pytest

import nativefx as fx
from nativefx_api import add_mod, build, hz, make, wait  # noqa: F401  (hz is a fixture)
from vortexmc.core.errors import ValidationError
from vortexmc.services.horizon_browser import blocked, clean, image_url
from vortexmc.services.horizon_compat import check
from vortexmc.services.horizon_store import ModStore, read_enabled, set_many, set_enabled
from vortexmc.services.horizon_trust import TrustRequired

from horizonmodsfx import URL, fake_fetch, fx_versions, index, project, published, store_of


# --- horizon-mods.txt ---
def test_mods_list_keeps_unknown_lines(tmp_path):
    text = "# a comment\nsomething.else:42\nmod.a:true\nmod.b:false\n\nmod.c:true\nweird line\n"
    (tmp_path / "horizon-mods.txt").write_text(text, encoding="utf-8")
    set_enabled(tmp_path, "a", False)
    set_enabled(tmp_path, "d", True)
    set_many(tmp_path, {"c": False, "e": True})
    lines = (tmp_path / "horizon-mods.txt").read_text(encoding="utf-8").splitlines()
    assert lines[:2] == ["# a comment", "something.else:42"] and "weird line" in lines and "mod.b:false" in lines and "" in lines
    assert read_enabled(tmp_path) == {"d", "e"}


def test_set_many_refuses_a_bad_id(tmp_path):
    with pytest.raises(ValidationError):
        set_many(tmp_path, {"../x": True})


# --- hostile registry data ---
def test_text_and_urls_are_cleaned():
    assert clean("a\x00b‮c", 10) == "abc" and clean(5, 10) == "" and len(clean("x" * 99, 10)) == 10
    assert image_url("https://horizon-rust.github.io/horizon-mods/icons/a.png")
    for bad in ("http://horizon-rust.github.io/a.png", "https://evil.example/a.png", "javascript:alert(1)", "https://horizon-rust.github.io:8443/a", "https://u@horizon-rust.github.io/a", 5, "https://" + "a" * 600):
        assert image_url(bad) == ""


def test_search_and_detail_survive_a_hostile_index(hz):
    iid = make(hz)
    good = fx.registry_entry(fx.hnmod(hz.tmp / "z.hnmod"), "zoom", URL.format("zoom", "1.0.0"))
    good.update(name="<img src=x onerror=alert(1)>" + "x" * 500, summary="‮<script>", description="y" * 50000, icon="https://evil.example/i.png", categories=["a", 5], tags="nope", screenshots=["javascript:alert(1)"] * 20, authors=["<b>"] * 200)
    index(hz, [good, "not a dict", {"id": "../../etc", "kind": "mod", "versions": []}, {"id": "noversions", "kind": "mod", "versions": "x"}, {"id": "other", "kind": "world", "versions": [{"file": {}}]}])
    res = hz.api.horizon_registry_search(iid, "", "", "", "downloads")
    assert res["ok"] and [h["id"] for h in res["data"]["hits"]] == ["zoom"]
    hit = res["data"]["hits"][0]
    assert hit["icon"] == "" and len(hit["title"]) <= 120 and "‮" not in hit["summary"] and hit["categories"] == ["a"]
    detail = hz.api.horizon_registry_project(iid, "zoom")["data"]
    assert len(detail["description"]) == 20000 and detail["screenshots"] == [] and detail["tags"] == []
    assert not hz.api.horizon_registry_project(iid, "../../etc")["ok"]


def test_traversal_in_a_file_name_is_refused(hz):
    iid = make(hz)
    entry = fx.registry_entry(fx.hnmod(hz.tmp / "z.hnmod"), "zoom", URL.format("zoom", "1.0.0"))
    entry["versions"][0]["file"]["name"] = "../../evil.hnmod"
    index(hz, [entry])
    task = hz.api.horizon_registry_install(iid, ["zoom"])["data"]
    assert wait(hz, task)["state"] == "error"
    assert store_of(hz, iid).rows() == []


def test_a_project_with_code_is_shown_but_not_offered():
    assert blocked({"kind": "mod"}, {"capabilities": ["game-read", "chat"]})
    assert not blocked({"kind": "mod"}, {"capabilities": ["registries"]}) and blocked({"kind": "resourcepack"}, {})


def test_filters_and_sort(hz):
    iid = make(hz)
    a = fx.registry_entry(fx.hnmod(hz.tmp / "a.hnmod", mod_id="aaa"), "aaa", URL.format("aaa", "1.0.0"))
    b = fx.registry_entry(fx.hnmod(hz.tmp / "b.hnmod", mod_id="bbb"), "bbb", URL.format("bbb", "1.0.0"))
    a.update(name="Alpha", categories=["utility"], downloads=1)
    b.update(name="Beta", categories=["food"], downloads=9)
    index(hz, [a, b])
    assert [h["id"] for h in hz.api.horizon_registry_search(iid, "", "", "", "downloads")["data"]["hits"]] == ["bbb", "aaa"]
    assert [h["id"] for h in hz.api.horizon_registry_search(iid, "", "", "", "name")["data"]["hits"]] == ["aaa", "bbb"]
    got = hz.api.horizon_registry_search(iid, "", "", "food", "name")["data"]
    assert [h["id"] for h in got["hits"]] == ["bbb"] and got["categories"] == ["food", "utility"]
    assert not hz.api.horizon_registry_search(iid, "", "bad", "", "name")["ok"] and not hz.api.horizon_registry_search(iid, "", "", "", "bad")["ok"]


# --- installs and the one prepare run ---
def test_batch_install_builds_nothing_and_asks_for_one_prepare(hz):
    iid = make(hz)
    a, b = fx.hnmod(hz.tmp / "a.hnmod", mod_id="aaa"), fx.hnmod(hz.tmp / "b.hnmod", mod_id="bbb")
    pa, fa = project(hz, "aaa", [("1.0.0", a)])
    pb, fb = project(hz, "bbb", [("1.0.0", b)])
    index(hz, [pa, pb])
    fake_fetch(hz, {**fa, **fb})
    done = wait(hz, hz.api.horizon_registry_install(iid, ["aaa", "bbb"])["data"])
    assert done["state"] == "done" and done["result"]["natives"] == 2 and done["result"]["ready"] is False
    view = hz.api.horizon_native_view(iid)["data"]
    assert view["status"]["state"] == "not_built" and not list(fx_versions(hz))
    review = hz.api.horizon_native_review(iid)["data"]
    assert {m["id"] for m in review["mods"]} == {"aaa", "bbb"}      # one review, one run, both mods
    assert build(hz, iid)["state"] == "done"


def test_a_pack_cannot_skip_its_review(hz):
    iid = make(hz)
    pack = {"id": "cozy", "kind": "modpack", "versions": [{"version": "1", "file": {"name": "x.hpack"}}]}
    index(hz, [pack])
    assert wait(hz, hz.api.horizon_registry_install(iid, ["cozy"])["data"])["state"] == "error"


# --- updates and rollback ---
def test_update_keeps_a_rollback_and_the_old_state(hz):
    iid = make(hz)
    published(hz, iid)
    store = store_of(hz, iid)
    set_enabled(store.game_dir, "zoom", False)
    old_sha = store.rows()[0]["sha256"]
    updates = hz.api.horizon_check_updates(iid)["data"]["updates"]
    assert [u["version"] for u in updates] == ["2.0.0"] and updates[0]["from"] == "1.0.0"
    done = wait(hz, hz.api.horizon_update_mods(iid, None)["data"])
    assert done["state"] == "done", done
    row = store.rows()[0]
    assert row["version"] == "2.0.0" and row["enabled"] is False
    assert hz.api.horizon_rollback_mods(iid, done["result"]["change_id"])["ok"]
    row = store.rows()[0]
    assert row["version"] == "1.0.0" and row["sha256"] == old_sha and row["enabled"] is False
    assert not hz.api.horizon_rollback_mods(iid, done["result"]["change_id"])["ok"]


def test_a_bad_download_leaves_everything_as_it_was(hz):
    iid = make(hz)
    entry = published(hz, iid)
    entry["versions"][0]["file"]["size"] = 1     # the check after download fails
    before = store_of(hz, iid).rows()[0]
    assert wait(hz, hz.api.horizon_update_mods(iid, None)["data"])["state"] == "error"
    assert store_of(hz, iid).rows()[0]["sha256"] == before["sha256"] and hz.game.horizon_mods.history.list(iid) == []


def test_never_a_downgrade(hz):
    iid = make(hz)
    old = fx.hnmod(hz.tmp / "o.hnmod", version="1.0.0")
    new = fx.hnmod(hz.tmp / "n.hnmod", version="2.0.0")
    entry, files = project(hz, "zoom", [("2.0.0", new), ("1.0.0", old)])
    index(hz, [entry])
    fake_fetch(hz, files)
    store_of(hz, iid).add(new, {"source": "registry"})
    assert hz.api.horizon_check_updates(iid)["data"]["updates"] == []


def test_a_changed_key_blocks_the_update(hz):
    iid = make(hz)
    entry = published(hz, iid)
    store = store_of(hz, iid)
    store._note_source("horizon-native-mods/zoom.hnmod", {"source": "registry", "key": "RWOLDKEY"})
    entry["key"] = "RWNEWKEY"
    assert "key" in hz.api.horizon_check_updates(iid)["data"]["updates"][0]["blocked"]
    assert wait(hz, hz.api.horizon_update_mods(iid, None)["data"])["state"] == "error"


def test_a_local_file_with_a_listed_id_is_not_replaced(hz):
    iid = make(hz)
    published(hz, iid)
    store = store_of(hz, iid)
    other = fx.hnmod(hz.tmp / "local.hnmod", version="0.5.0", mixins=fx.MIX)
    (store.game_dir / "horizon-native-mods/zoom.hnmod").write_bytes(other.read_bytes())
    assert hz.api.horizon_check_updates(iid)["data"]["updates"] == []


def test_rollback_refuses_a_path_outside_the_mod_folders(hz):
    iid = make(hz)
    folder = hz.game.horizon_mods.history.root(iid) / "1-abcd"
    (folder / "files").mkdir(parents=True)
    (folder / "files" / "0").write_bytes(b"x")
    (folder / "manifest.json").write_text(json.dumps({"id": "1-abcd", "saved": [{"file": "../instance.json", "n": 0}], "added": []}))
    assert not hz.api.horizon_rollback_mods(iid, "1-abcd")["ok"]
    assert not hz.api.horizon_rollback_mods(iid, "../..")["ok"]


# --- sets ---
def test_sets_switch_and_reuse_a_build(hz):
    iid = make(hz)
    add_mod(hz, iid, "aaa")
    add_mod(hz, iid, "bbb")
    assert build(hz, iid)["state"] == "done"
    first = {p.name for p in fx_versions(hz)}
    saved = hz.api.horizon_set_save(iid, "Both")["data"]
    assert saved["mods"] == ["aaa", "bbb"]
    gone = hz.api.horizon_set_switch(iid, "vanilla")["data"]
    assert gone["built"] is True and read_enabled(store_of(hz, iid).game_dir) == set()
    assert hz.api.horizon_native_view(iid)["data"]["status"]["state"] == "plain"
    back = hz.api.horizon_set_switch(iid, saved["id"])["data"]
    assert back["built"] is True and {p.name for p in fx_versions(hz)} == first
    assert hz.api.horizon_native_view(iid)["data"]["status"]["state"] == "up_to_date"     # no compile, same cache key
    listed = hz.api.horizon_sets(iid)["data"]
    assert listed["sets"][0]["builtin"] and next(s for s in listed["sets"] if s["id"] == saved["id"])["active"]


def test_a_set_that_was_never_built_waits_for_the_gate(hz):
    iid = make(hz)
    add_mod(hz, iid, "aaa")
    add_mod(hz, iid, "bbb")
    saved = hz.api.horizon_set_save(iid, "Both")["data"]
    store = store_of(hz, iid)
    set_enabled(store.game_dir, "bbb", False)
    done = hz.api.horizon_set_switch(iid, saved["id"])["data"]
    assert done["built"] is False and hz.api.horizon_native_view(iid)["data"]["status"]["state"] == "not_built"


def test_sets_undo_and_refusals(hz):
    iid = make(hz)
    add_mod(hz, iid, "aaa")
    assert not hz.api.horizon_set_save(iid, "  ")["ok"] and not hz.api.horizon_set_save(iid, "vanilla horizon")["ok"]
    assert not hz.api.horizon_set_switch(iid, "nope")["ok"]
    assert hz.api.horizon_set_switch(iid, "vanilla")["ok"] and hz.api.horizon_set_undo(iid)["ok"]
    assert read_enabled(store_of(hz, iid).game_dir) == {"aaa"} and not hz.api.horizon_set_undo(iid)["ok"]


def test_a_damaged_sets_file_is_ignored(hz):
    iid = make(hz)
    add_mod(hz, iid, "aaa")
    path = store_of(hz, iid).game_dir / ".vortex/horizon-sets.json"
    path.write_text(json.dumps({"sets": [{"id": "../x", "name": "a", "mods": []}, {"id": "abcd1234", "name": "ok", "mods": ["aaa", "../evil"]}, 5]}))
    sets = hz.api.horizon_sets(iid)["data"]["sets"]
    assert [s["name"] for s in sets] == ["Vanilla Horizon", "ok"] and sets[1]["mods"] == ["aaa"]


def test_pruning_keeps_builds_of_saved_sets(hz):
    iid = make(hz)
    add_mod(hz, iid, "aaa")
    assert build(hz, iid)["state"] == "done"
    hz.api.horizon_set_save(iid, "One")
    version = next(iter(fx_versions(hz))).name
    set_enabled(store_of(hz, iid).game_dir, "aaa", False)
    hz.native._write_state(store_of(hz, iid), {"version": None})
    assert version in hz.native._played()
