"""The feel bridge methods end to end through Api, and the settings/session they rely on."""
import pytest
from worldfx import png

from vortexmc.api import Api
from vortexmc.core.config import ConfigStore


@pytest.fixture
def api(ctx):
    return Api(ctx)


def test_session_round_trip_and_validation(api, ctx):
    assert api.save_session({"route": "/discover", "scroll": 340, "instance": "abc-1", "tab": "mods", "query": "sodium",
                             "filters": {"kind": "mod", "sort": "downloads", "incompat": False}})["ok"]
    assert ctx.config.get()["session"]["query"] == "sodium"
    again = ConfigStore(ctx.paths.config_file)
    again.load()
    assert again.get()["session"]["scroll"] == 340                 # it survives a restart
    for bad in ({"route": "../../x"}, {"route": "javascript:alert(1)"}, {"scroll": -1}, {"scroll": "a"},
                {"query": "x" * 101}, {"instance": "../x"}, {"filters": {"a": {"nested": 1}}},
                {"filters": {f"k{i}": 1 for i in range(13)}}, {"filters": {"a b": 1}}, "text", None):
        assert not api.save_session(bad)["ok"], bad
    assert ctx.config.get()["session"]["query"] == "sodium"       # refused saves change nothing


def test_new_settings_have_safe_defaults_and_validate(api):
    cfg = api.get_config()["data"]
    assert cfg["launcher"]["start_on"] == "last" and cfg["launcher"]["prefetch"] is True
    assert cfg["downloads"]["resume"] == "ask" and cfg["trash"] == {"keep_days": 7, "max_mb": 2048}
    assert api.set_config({"trash": {"keep_days": 30, "max_mb": 4096}, "downloads": {"resume": "auto"}})["ok"]
    for bad in ({"trash": {"keep_days": 0}}, {"trash": {"max_mb": 10}}, {"downloads": {"resume": "yes"}},
                {"launcher": {"start_on": "somewhere"}}, {"trash": {"max_mb": 99999999}}):
        assert not api.set_config(bad)["ok"], bad


def test_trash_methods_and_undo_a_screenshot(api, ctx):
    created = api._game.instances.create("T", "1.21.1")
    shots = api._game.instances.game_dir(created["id"]) / "screenshots"
    shots.mkdir(parents=True)
    (shots / "a.png").write_bytes(png())
    shot = api.list_screenshots(created["id"])["data"][0]["id"]
    res = api.delete_screenshot(created["id"], shot)
    assert res["ok"] and not (shots / "a.png").exists()
    listed = api.list_trash()["data"]
    assert listed["items"][0]["label"] == "a.png" and listed["stats"]["count"] == 1
    assert api.restore_trash(res["data"][0])["ok"] and (shots / "a.png").is_file()
    again = api.delete_screenshot(created["id"], shot)["data"]
    assert api.purge_trash(again[0])["ok"] and not (shots / "a.png").exists() and api.list_trash()["data"]["items"] == []
    assert not api.restore_trash("../nope")["ok"] and not api.purge_trash(5)["ok"]


def test_delete_instance_goes_to_the_trash_unless_permanent(api):
    one = api._game.instances.create("One", "1.21.1")
    info = api.instance_delete_info(one["id"])["data"]
    assert info["needs_confirm"] and info["fits"]
    out = api.delete_instance(one["id"])["data"]
    assert out["mode"] == "trash" and api.list_trash()["data"]["items"][0]["kind"] == "instance"
    assert api.restore_trash(out["trash_id"])["ok"] and api.get_instance(one["id"])["ok"]
    assert api.delete_instance(one["id"], "permanent")["data"]["trash_id"] == ""
    assert not api.delete_instance(one["id"], "shred")["ok"]


def test_downloads_methods_on_an_empty_queue(api):
    assert api.list_downloads()["data"] == {"groups": [], "resumable": 0, "policy": "ask"}
    assert api.resume_downloads()["data"] is None
    assert not api.resume_downloads("nope")["ok"] and not api.pause_download("nope")["ok"]
    assert api.dismiss_downloads("nope")["ok"]


def test_prefetch_bridge_validates(api):
    api.set_config({"launcher": {"prefetch": False}})           # never touch the real network from tests
    assert api.prefetch("discover", {"source": "modrinth", "project_id": "AAA", "kind": "mod"})["data"] == {"state": "skipped", "reason": "off"}
    for bad in (("download", {}), ("instance", {"id": "../x"}), ("discover", "x")):
        assert not api.prefetch(*bad)["ok"]
    assert api.cancel_prefetch("discover", {"bad": 1})["data"] is False


def test_integrations_report_the_taskbar_backend(api):
    t = api.get_integrations()["data"]["taskbar"]
    assert set(t) == {"backend", "active", "state", "fraction"}
