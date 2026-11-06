"""P10 world transfer: Copy and Move on the same and different volumes (temp dirs, the volume check faked), verification
failure, cancel cleanup, conflicts, undo for both modes, running/locked/Horizon blocks, version rules, links, names."""
import os
import sys

import pytest

from vortexmc.core.errors import TaskCancelled, ValidationError
from vortexmc.services import world_copy
from vortexmc.services.world_facts import compare, flags, sanitize_folder, session_locked
from vortexmc.services.world_transfer import STAGE, TransferBlocked
from worldmovefx import Task, client_jar, env  # noqa: F401  (env is a fixture)


def stages(saves):
    return [p for p in saves.iterdir() if STAGE.match(p.name)] if saves.is_dir() else []


def run(env, mode="copy", worlds=("World1",), targets=None, **options):
    task = Task()
    out = env.transfer.run(env.a["id"], list(worlds), targets or [env.b["id"]], mode, options, task)
    return out, task


def test_copy_same_volume_keeps_the_source_and_undo_trashes_the_copy(env):
    env.world(env.a)
    out, task = run(env)
    assert out["done"][0]["how"] == "copy" and (env.saves(env.a) / "World1").is_dir()
    copy = env.saves(env.b) / "World1"
    assert (copy / "region" / "r.0.0.mca").stat().st_size == 5000 and not (copy / "session.lock").exists()
    assert stages(env.saves(env.b)) == [] and any("/s" in m or "of" in m for m in task.messages)
    assert any(e["action"] == "world_transfer" for e in env.audit.tail())
    env.transfer.undo(out["undo_id"], Task())
    assert not copy.exists() and env.trash.list()[0]["reason"] == "undo"
    with pytest.raises(ValidationError):
        env.transfer.undo(out["undo_id"], Task())


def test_move_same_volume_is_one_rename_and_undo_moves_it_back(env):
    env.world(env.a)
    inode = (env.saves(env.a) / "World1" / "level.dat").stat().st_ino
    out, _ = run(env, "move")
    assert out["done"][0]["how"] == "rename" and not (env.saves(env.a) / "World1").exists()
    assert (env.saves(env.b) / "World1" / "level.dat").stat().st_ino == inode
    env.transfer.undo(out["undo_id"], Task())
    assert (env.saves(env.a) / "World1" / "level.dat").stat().st_ino == inode and not (env.saves(env.b) / "World1").exists()


def test_move_across_volumes_copies_verifies_and_trashes_the_source(env):
    env.same = False
    env.world(env.a)
    out, _ = run(env, "move")
    assert out["done"][0]["how"] == "move_copy" and not (env.saves(env.a) / "World1").exists()
    assert (env.saves(env.b) / "World1" / "level.dat").is_file() and env.trash.list()[0]["reason"] == "move"
    env.transfer.undo(out["undo_id"], Task())
    assert (env.saves(env.a) / "World1" / "level.dat").is_file() and not (env.saves(env.b) / "World1").exists()
    assert [r["reason"] for r in env.trash.list()] == ["undo"]


def test_verification_failure_leaves_nothing_behind(env, monkeypatch):
    env.world(env.a)
    real = world_copy.copy_world

    def lossy(src, dest, plan, meter, check):
        real(src, dest, plan, meter, check)
        (dest / "region" / "r.0.0.mca").write_bytes(b"short")
    monkeypatch.setattr(world_copy, "copy_world", lossy)
    out, _ = run(env)
    assert out["failed"] and "does not match" in out["failed"][0]["error"] and out["undo_id"] == ""
    assert not (env.saves(env.b) / "World1").exists() and stages(env.saves(env.b)) == []
    assert (env.saves(env.a) / "World1" / "level.dat").is_file()


def test_cancel_cleans_up_the_temp_folder(env):
    env.world(env.a, size=5 * 1024 * 1024)
    with pytest.raises(TaskCancelled):
        env.transfer.run(env.a["id"], ["World1"], [env.b["id"]], "copy", {}, Task(cancel_after=3))
    assert stages(env.saves(env.b)) == [] and not (env.saves(env.b) / "World1").exists()


def test_sweep_removes_stages_a_crash_left(env):
    env.saves(env.b).mkdir(parents=True)
    (env.saves(env.b) / ".vortex-transfer-0123abcd" / "region").mkdir(parents=True)
    (env.saves(env.b) / ".hidden-but-mine").mkdir()
    assert env.transfer.sweep() == 1 and (env.saves(env.b) / ".hidden-but-mine").is_dir()


def test_conflicts_rename_skip_replace_with_backup(env):
    env.world(env.a)
    env.world(env.b, title="Theirs")
    out, _ = run(env, conflict="skip")
    assert out["skipped"] and not out["done"]
    out, _ = run(env, conflict="rename")
    assert out["done"][0]["name"] == "World1 (2)"
    out, _ = run(env, conflict="replace", backup_first=True)
    assert out["done"][0]["name"] == "World1" and env.backups.list(env.b["id"])
    replaced = [r for r in env.trash.list() if r["reason"] == "replace"]
    assert replaced and replaced[0]["world_name"] == "Theirs"
    env.transfer.undo(out["undo_id"], Task())
    assert {r["reason"] for r in env.trash.list()} == {"undo"}
    assert any(p.name == "World1" for p in env.saves(env.b).iterdir())


def test_running_instances_block_with_a_reason(env):
    env.world(env.a)
    env.active.add(env.b["id"])
    plan = env.transfer.plan(env.a["id"], ["World1"], [env.b["id"]], "copy")
    assert {"code": "target_running", "instance_id": env.b["id"]} in plan["blocked"]
    with pytest.raises(TransferBlocked, match="target"):
        run(env)
    env.active = {env.a["id"]}
    with pytest.raises(TransferBlocked, match="source"):
        run(env)


@pytest.mark.skipif(sys.platform == "win32", reason="POSIX record locks")
def test_a_held_session_lock_blocks(env):
    import fcntl
    w = env.world(env.a)
    assert not session_locked(w)
    pid = os.fork()
    if pid == 0:     # another process holds the lock, as the game would
        fd = os.open(w / "session.lock", os.O_RDWR)
        fcntl.lockf(fd, fcntl.LOCK_EX)
        os.write(fd, b"L")
        import time
        time.sleep(3)
        os._exit(0)
    import time
    deadline = time.time() + 2
    while time.time() < deadline and not session_locked(w):
        time.sleep(0.02)
    try:
        plan = env.transfer.plan(env.a["id"], ["World1"], [env.b["id"]], "copy")
        assert any(b["code"] == "world_open" for b in plan["blocked"])
    finally:
        os.kill(pid, 9)
        os.waitpid(pid, 0)


def test_version_rules(env):
    newer = {"data_version": 5000, "version": "26.3", "modded": False}
    older = {"data_version": 3000, "version": "1.20.1", "modded": True}
    target = {"mc_version": "1.21.4", "loader": ""}
    assert [f["code"] for f in flags(newer, target, 4189, "")] == ["newer"]
    assert [(f["level"], f["code"]) for f in flags(older, target, 4189, "fabric")] == [("amber", "older"), ("blue", "modded")]
    assert compare({"data_version": None, "version": "1.21.1"}, "1.21.4", None) == "older"
    assert compare({"data_version": None, "version": "26.4-snapshot-7"}, "1.21.4", None) == "unknown"
    env.jars["1.21.4"] = client_jar(env.paths.root / "jars" / "c.jar", 4189)
    env.world(env.a, data_version=4300, version="1.21.5")
    plan = env.transfer.plan(env.a["id"], ["World1"], [env.b["id"]], "copy")
    assert plan["targets"][0]["worlds"]["World1"]["worst"] == "red"
    with pytest.raises(TransferBlocked, match="newer"):
        run(env)
    out, _ = run(env, accept_risk=True)
    assert out["done"]


def test_links_in_a_world_are_refused(env, tmp_path):
    w = env.world(env.a)
    (tmp_path / "elsewhere").mkdir()
    try:
        os.symlink(tmp_path / "elsewhere", w / "region" / "escape", target_is_directory=True)
    except OSError:
        pytest.skip("symlinks not available")
    plan = env.transfer.plan(env.a["id"], ["World1"], [env.b["id"]], "copy")
    assert plan["worlds"][0]["problem"] == "links" and plan["blocked"][0]["code"] == "links"
    with pytest.raises(TransferBlocked):
        run(env)


def test_folder_names_are_safe_on_every_os():
    assert sanitize_folder("con") == "con_" and sanitize_folder("LPT1.txt") == "LPT1.txt_"
    assert sanitize_folder("World...  ") == "World" and sanitize_folder('a<b>c:"d|e?*') == "a_b_c__d_e__"
    assert sanitize_folder("../..") == "World" and sanitize_folder("") == "World" and sanitize_folder(None) == "World"
    assert len(sanitize_folder("x" * 300)) == 80 and sanitize_folder("a/b\\c") == "a_b_c"


def test_horizon_and_bad_arguments_are_refused(env):
    env.world(env.a)
    hz = env.instances.create("Hz", "26.3", kind="horizon")
    with pytest.raises(TransferBlocked, match="Horizon"):
        env.transfer.plan(hz["id"], ["World1"], [env.b["id"]], "copy")
    plan = env.transfer.plan(env.a["id"], ["World1"], [hz["id"]], "copy")
    assert plan["targets"][0]["blocked"] == ["horizon"]
    for args in ((["../x"], [env.b["id"]], "copy"), (["World1"], [env.a["id"]], "copy"), (["World1"], [env.b["id"]], "warp"),
                 (["World1"], [env.b["id"], hz["id"]], "move"), ([], [env.b["id"]], "copy"), (["World1"], "b", "copy")):
        with pytest.raises(ValidationError):
            env.transfer.plan(env.a["id"], *args)


def test_not_enough_space_blocks(env):
    env.world(env.a)
    env.free = 10
    plan = env.transfer.plan(env.a["id"], ["World1"], [env.b["id"]], "copy")
    assert "no_space" in plan["targets"][0]["blocked"]
    env.free = 1 << 40
    assert env.transfer.plan(env.a["id"], ["World1"], [env.b["id"]], "move")["targets"][0]["need"] == 0


def test_copy_to_several_targets(env):
    env.world(env.a)
    c = env.instances.create("Gamma", "1.21.4")
    out, _ = run(env, targets=[env.b["id"], c["id"]])
    assert len(out["done"]) == 2 and (env.saves(c) / "World1" / "level.dat").is_file()


def test_bridge_takes_ids_and_validates(ctx):
    from vortexmc.api import Api
    api = Api(ctx)
    a = api._game.instances.create("A", "1.21.4")
    b = api._game.instances.create("B", "1.21.4")
    for bad in ((a["id"], "/etc", [b["id"]]), (a["id"], ["../../x"], [b["id"]]), (a["id"], ["W"], ["/tmp"]), ("../a", ["W"], [b["id"]])):
        assert api.plan_world_transfer(*bad)["ok"] is False
    assert api.start_world_transfer(a["id"], ["W"], [b["id"]], "copy", {"accept_risk": "yes"})["ok"] is False
    assert api.restore_world_trash("x", "", "explode")["ok"] is False
    assert api.purge_world_trash("abc")["ok"] is False
    assert api.list_world_trash()["data"]["items"] == [] and api.empty_world_trash()["data"] == 0
    assert api.undo_world_transfer("nope")["ok"] is True      # a task that reports the error
