"""World transfer with Horizon instances. Facts measured on a real machine (2026-11-06): Horizon keeps vanilla-format saves
in `<instance>/minecraft/saves`, lists a copied 26.2 Java world, opens it, and rewrites its DataVersion 4903 -> 5023."""
import pytest

from vortexmc.services.world_transfer import TransferBlocked
from worldmovefx import Task, client_jar, env  # noqa: F401  (env is a fixture)

HZ_DV, JAVA_DV = 5023, 4903


@pytest.fixture
def hz(env):
    env.jars["26.3"] = client_jar(env.paths.root / "jars" / "26.3.jar", HZ_DV)
    env.jars["26.2"] = client_jar(env.paths.root / "jars" / "26.2.jar", JAVA_DV)
    env.java = env.instances.create("Pack", "26.2", loader="fabric", loader_version="0.18.0")
    return env.instances.create("Horizon", "26.3", kind="horizon")


def codes(plan, folder="World1"):
    return [f["code"] for f in plan["targets"][0]["worlds"][folder]["flags"]]


def test_an_older_java_world_copies_into_horizon_saves_and_mods_are_marked_as_left_behind(env, hz):
    env.world(env.java, version="26.2", data_version=JAVA_DV, modded=True)
    plan = env.transfer.plan(env.java["id"], ["World1"], [hz["id"]], "copy")
    assert plan["blocked"] == [] and codes(plan) == ["older", "horizon_mods"]
    assert plan["targets"][0]["worlds"]["World1"]["worst"] == "amber"
    out = env.transfer.run(env.java["id"], ["World1"], [hz["id"]], "copy", {}, Task())
    copy = env.instances.game_dir(hz["id"]) / "saves" / "World1"
    assert out["done"][0]["how"] == "copy" and (copy / "level.dat").is_file()
    assert [w["folder"] for w in env.worlds.list(hz["id"])] == ["World1"]
    env.transfer.undo(out["undo_id"], Task())
    assert not copy.exists() and env.trash.list()[0]["instance_id"] == hz["id"]


def test_a_world_newer_than_horizon_is_refused_even_with_accept_risk(env, hz):
    env.world(env.java, version="27.1", data_version=HZ_DV + 100)
    plan = env.transfer.plan(env.java["id"], ["World1"], [hz["id"]], "copy")
    assert codes(plan) == ["horizon_newer", "horizon_mods"] and plan["targets"][0]["blocked"] == ["horizon_newer"]
    with pytest.raises(TransferBlocked, match="newer Minecraft"):
        env.transfer.run(env.java["id"], ["World1"], [hz["id"]], "copy", {"accept_risk": True}, Task())
    assert not (env.instances.game_dir(hz["id"]) / "saves" / "World1").exists()


def test_a_horizon_world_to_an_older_java_instance_needs_the_usual_confirm(env, hz):
    env.world(hz, version="26.3", data_version=HZ_DV)
    plan = env.transfer.plan(hz["id"], ["World1"], [env.java["id"]], "move")
    assert plan["blocked"] == [] and codes(plan)[0] == "newer"
    with pytest.raises(TransferBlocked, match="Confirm"):
        env.transfer.run(hz["id"], ["World1"], [env.java["id"]], "move", {}, Task())
    out = env.transfer.run(hz["id"], ["World1"], [env.java["id"]], "move", {"accept_risk": True}, Task())
    assert out["done"][0]["how"] == "rename" and not (env.instances.game_dir(hz["id"]) / "saves" / "World1").exists()


def test_horizon_to_horizon_same_version_and_cross_disk_move_uses_the_world_trash(env, hz):
    env.same = False
    other = env.instances.create("Horizon 2", "26.3", kind="horizon")
    env.world(hz, version="26.3", data_version=HZ_DV)
    plan = env.transfer.plan(hz["id"], ["World1"], [other["id"]], "move")
    assert plan["blocked"] == [] and codes(plan) == []
    out = env.transfer.run(hz["id"], ["World1"], [other["id"]], "move", {}, Task())
    assert out["done"][0]["how"] == "move_copy" and env.trash.list()[0]["instance_exists"] is True
    env.transfer.undo(out["undo_id"], Task())
    assert (env.instances.game_dir(hz["id"]) / "saves" / "World1" / "level.dat").is_file()


def test_a_running_horizon_target_blocks(env, hz):
    env.world(env.java, version="26.2", data_version=JAVA_DV)
    env.active.add(hz["id"])
    plan = env.transfer.plan(env.java["id"], ["World1"], [hz["id"]], "copy")
    assert plan["targets"][0]["blocked"] == ["target_running"]
