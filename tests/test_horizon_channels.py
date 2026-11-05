"""Build channels: one per instance for life, enforced in the backend, with migration, updates and convert."""
import json
import sys

import pytest

import nativefx as fx
from nativefx_api import add_mod, build, hz, layout, make, wait  # noqa: F401
from vortexmc.services.horizon_release import Release
from vortexmc.services.horizon_channels import horizon_has_mods_only, newer
from vortexmc.services.horizon_native import ChannelMismatch
from vortexmc.services.instances import horizon_has_mods

posix = pytest.mark.skipif(sys.platform == "win32", reason="the fake tools are shebang scripts")
BASE = "nightly-2026-11-03-abc1234"
NEW = Release("nightly-2026-11-05-def5678", "Nightly 2026-11-05 · def5678", "a", "u", 1, "s")


def nightly(hz, name="N"):
    return hz.game.instances.create(name, "26.3", kind="horizon", channel="nightly")["id"]


def legacy(hz, *files):
    """An instance as it was before channels."""
    iid = nightly(hz)
    path = hz.game.instances._dir(iid) / "instance.json"
    data = json.loads(path.read_text())
    del data["horizon_channel"], data["horizon_auto_update"]
    path.write_text(json.dumps(data))
    for name in files:
        target = hz.game.instances.game_dir(iid) / name
        target.parent.mkdir(parents=True, exist_ok=True)
        target.write_text("x")
    return iid, path


# --- creation and migration ---
def test_channel_is_fixed_at_creation(hz):
    reply = hz.api.create_instance({"type": "horizon", "name": "A", "channel": "native"})
    assert reply["data"]["horizon_channel"] == "native"
    assert hz.api.create_instance({"type": "horizon", "name": "B"})["data"]["horizon_channel"] == "nightly"
    assert not hz.api.create_instance({"type": "horizon", "name": "C", "channel": "both"})["ok"]
    iid = reply["data"]["id"]
    assert not hz.api.update_instance(iid, {"horizon_channel": "nightly"})["ok"]


@pytest.mark.parametrize("files,want", [((), "nightly"), (("horizon-native-mods/a.hnmod",), "native"), (("horizon-mods/a.hmod",), "native"),
                                        (("horizon-mods/f/horizon-mod.toml",), "native"), ((".vortex/horizon-native.json",), "native"), (("shaderpacks/a.hshader",), "nightly")])
def test_migration(hz, files, want):
    iid, path = legacy(hz, *files)
    assert hz.game.instances.get(iid)["horizon_channel"] == want
    assert json.loads(path.read_text())["horizon_channel"] == want    # written once, then it is the instance's own


def test_an_unknown_stored_channel_is_settled_again(hz):
    iid, path = legacy(hz)
    data = json.loads(path.read_text())
    data["horizon_channel"] = "both"
    path.write_text(json.dumps(data))
    assert hz.game.instances.get(iid)["horizon_channel"] == "nightly"


def test_other_instance_types_get_no_channel(hz):
    assert "horizon_channel" not in hz.game.instances.get(hz.game.instances.create("V", "1.21")["id"])


# --- enforcement ---
def test_nightly_refuses_mods_everywhere(hz):
    iid = nightly(hz)
    code = lambda r: r["error"]["code"]   # noqa: E731
    raw = fx.hnmod(hz.tmp / "z.hnmod").read_bytes()
    import base64
    assert code(hz.api.horizon_native_add_dropped(iid, "z.hnmod", base64.b64encode(raw).decode())) == "channel_mismatch"
    assert code(hz.api.horizon_native_review(iid)) == "channel_mismatch"
    assert code(hz.api.horizon_native_build(iid, "x")) == "channel_mismatch"
    assert code(hz.api.horizon_registry_install(iid, ["zoom"])) == "channel_mismatch"
    assert code(hz.api.horizon_native_add_file(iid)) == "channel_mismatch"
    assert code(hz.api.horizon_native_add_folder(iid)) == "channel_mismatch"


def test_nightly_with_mods_will_not_launch(hz):
    iid = nightly(hz)
    (hz.game.instances.game_dir(iid) / "horizon-mods").mkdir()
    (hz.game.instances.game_dir(iid) / "horizon-mods/a.hmod").write_text("x")
    with pytest.raises(ChannelMismatch, match="Nightly"):
        hz.game.horizon.require_prepared(hz.game.instances.get(iid))


def test_nightly_plays_official_builds_only(hz):
    iid = nightly(hz)
    instance = hz.game.instances.get(iid)
    hz.game.horizon.require_prepared(instance)
    plan = hz.game.horizon.plan(instance, {"name": "A"}, hz.game.instances.folder(iid))
    assert plan.command[0] == str(hz.game.horizon.program(BASE, "horizon-client"))
    hz.game.instances.update(iid, {"horizon_build": "native-aaaaaaa-000000000000"})   # written behind the bridge's back
    with pytest.raises(ChannelMismatch):
        hz.game.horizon.require_prepared(hz.game.instances.get(iid))


def test_native_refuses_an_official_build_and_an_empty_instance(hz):
    iid = make(hz)
    with pytest.raises(ChannelMismatch, match="no mods"):
        hz.game.horizon.require_prepared(hz.game.instances.get(iid))
    add_mod(hz, iid)
    hz.game.instances.update(iid, {"horizon_build": BASE})
    with pytest.raises(ChannelMismatch, match="Nightly build"):
        hz.game.horizon.require_prepared(hz.game.instances.get(iid))


def test_the_bridge_only_stores_builds_of_the_channel(hz):
    one, two = nightly(hz), make(hz)
    assert hz.api.update_instance(one, {"horizon_build": BASE})["ok"]
    assert hz.api.update_instance(one, {"horizon_build": ""})["ok"]
    assert hz.api.update_instance(one, {"horizon_build": "native-aaaaaaa-000000000000"})["error"]["code"] == "channel_mismatch"
    assert hz.api.update_instance(two, {"horizon_build": BASE})["error"]["code"] == "channel_mismatch"


def test_builds_list_only_the_channel(hz):
    view = hz.api.horizon_instance_builds(nightly(hz))["data"]
    assert view["channel"] == "nightly" and [o["value"] for o in view["options"]] == [BASE] and view["newest"]
    assert hz.api.horizon_instance_builds(make(hz))["data"]["options"] == []


@posix
def test_native_builds_listed_are_exactly_this_instances(hz):
    iid = make(hz, "A")
    add_mod(hz, iid)
    version = build(hz, iid)["result"]["version"]
    view = hz.api.horizon_instance_builds(iid)["data"]
    assert [o["value"] for o in view["options"]] == [version]
    assert hz.game.instances.get(iid)["id"] and hz.api.get_instance(iid)["data"]["horizon_subtitle"].startswith("Built on")
    other = make(hz, "B")
    add_mod(hz, other, mod_id="hud")
    assert hz.api.horizon_instance_builds(other)["data"]["options"] == []
    assert hz.api.update_instance(other, {"horizon_build": version})["error"]["code"] == "channel_mismatch"


# --- updates ---
def test_update_status(hz):
    iid = nightly(hz)
    hz.game.horizon.latest = lambda: NEW
    status = hz.api.horizon_channel_status(iid, True)["data"]
    assert status["update_available"] and status["latest"]["title"] == NEW.title
    assert hz.api.horizon_channel_status(make(hz))["data"]["update_available"] is False
    from vortexmc.core.errors import NetworkError

    def down():
        raise NetworkError("offline")
    hz.game.horizon.latest = down
    assert hz.api.horizon_channel_status(iid, True)["data"]["error"]    # a line of text, not a failed page


def test_newer_never_goes_backwards():
    assert newer("nightly-2026-11-05-a", "nightly-2026-11-04-b") and newer("nightly-2026-11-05-a", "nightly-2026-11-05-b")
    assert not newer("nightly-2026-11-03-a", "nightly-2026-11-04-b") and not newer("nightly-2026-11-04-b", "nightly-2026-11-04-b")


def fake_setup(hz):
    calls = []
    hz.game.horizon.setup = lambda task: calls.append(task) or {"id": NEW.id, "title": NEW.title}
    hz.game.horizon.latest = lambda: NEW
    return calls


def test_update_keeps_the_instance_folder(hz):
    iid = nightly(hz)
    world = hz.game.instances.game_dir(iid) / "saves/w/level.dat"
    world.parent.mkdir(parents=True)
    world.write_text("mine")
    hz.game.instances.update(iid, {"horizon_build": BASE})
    fake_setup(hz)
    done = wait(hz, hz.api.horizon_update_instance(iid)["data"])
    assert done["state"] == "done" and world.read_text() == "mine"
    assert hz.game.instances.get(iid)["horizon_build"] == ""


def test_native_never_updates_in_place(hz):
    iid = make(hz)
    add_mod(hz, iid)
    calls = fake_setup(hz)
    assert wait(hz, hz.api.horizon_update_instance(iid)["data"])["state"] == "error"
    assert not calls
    hz.game.horizon_channels.before_launch(hz.game.instances.get(iid), None, lambda text: None)
    assert not calls


def test_auto_update_only_when_on_and_never_blocks(hz):
    iid = nightly(hz)
    calls = fake_setup(hz)
    notes = []
    hz.game.horizon_channels.before_launch(hz.game.instances.get(iid), "task", notes.append)
    assert not calls
    assert hz.api.update_instance(iid, {"horizon_auto_update": True})["ok"]
    hz.game.horizon_channels.before_launch(hz.game.instances.get(iid), "task", notes.append)
    assert calls == ["task"] and "Updating" in notes[0]
    from vortexmc.core.errors import NetworkError

    def down(task):
        raise NetworkError("offline")
    hz.game.horizon.setup = down
    hz.game.horizon_channels.before_launch(hz.game.instances.get(iid), "task", notes.append)
    assert "playing the installed build" in notes[-1]


@posix
def test_moving_the_base_is_asked_for_and_needs_a_rebuild(hz):
    iid = make(hz)
    add_mod(hz, iid)
    build(hz, iid)
    fake_setup(hz)
    assert hz.api.horizon_native_base_status(iid)["data"]["newer"]
    assert hz.api.horizon_native_view(iid)["data"]["status"]["state"] == "up_to_date"
    assert not hz.api.horizon_native_move_base(iid, False)["ok"]
    assert wait(hz, hz.api.horizon_native_move_base(iid, True)["data"])["state"] == "done"
    assert hz.api.horizon_native_view(iid)["data"]["status"]["state"] == "needs_rebuild"
    assert hz.native.client_for(hz.game.instances.get(iid))    # the old build keeps playing until then


# --- convert ---
def fill(hz, iid):
    game = hz.game.instances.game_dir(iid)
    for name in ("saves/w/level.dat", "options.txt", "horizon-mods/a.hmod", "logs/x.log"):
        (game / name).parent.mkdir(parents=True, exist_ok=True)
        (game / name).write_text("x")
    (game / "saves/link").symlink_to("/etc")
    return game


@posix
def test_convert_copies_worlds_not_mods_and_leaves_the_original(hz):
    iid = make(hz, "Mine")
    add_mod(hz, iid)
    game = fill(hz, iid)
    before = sorted(str(p) for p in game.rglob("*"))
    assert not hz.api.horizon_convert_instance(iid, False)["ok"]
    done = wait(hz, hz.api.horizon_convert_instance(iid, True)["data"])
    assert done["state"] == "done"
    made = done["result"]
    assert made["horizon_channel"] == "nightly" and made["name"] == "Mine (Nightly)"
    copy = hz.game.instances.game_dir(made["id"])
    assert (copy / "saves/w/level.dat").is_file() and (copy / "options.txt").is_file()
    for gone in ("horizon-mods", "horizon-native-mods", "logs", ".vortex", "saves/link"):
        assert not (copy / gone).exists()
    assert sorted(str(p) for p in game.rglob("*")) == before
    assert hz.game.instances.get(iid)["horizon_channel"] == "native"
    hz.game.horizon.require_prepared(hz.game.instances.get(made["id"]))


def test_convert_refused_while_running(hz):
    iid = nightly(hz)
    hz.game.horizon_channels.is_active = lambda i: True
    done = wait(hz, hz.api.horizon_convert_instance(iid, True)["data"])
    assert done["state"] == "error" and "Stop the game" in done["error"]


def test_leftover_build_record_is_not_a_mod(tmp_path):
    (tmp_path / ".vortex").mkdir()
    (tmp_path / ".vortex/horizon-native.json").write_text("{}")
    assert horizon_has_mods(tmp_path) and not horizon_has_mods_only(tmp_path)
