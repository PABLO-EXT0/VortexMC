"""Worlds and whole instances: info for the dialog, trash vs permanent, backups, refusals."""
import pytest

from test_trash import Env
from vortexmc.core.errors import ValidationError
from vortexmc.services.backups import Backups
from vortexmc.services.removal import Removal
from vortexmc.services.trash import TooBigForTrash
from vortexmc.services.worlds import Worlds


@pytest.fixture
def env(tmp_path):
    e = Env(tmp_path, max_mb=256)
    e.worlds = Worlds(e.instances, lambda i: i in e.active)
    e.backups = Backups(e.paths, e.instances, e.worlds, lambda i: i in e.active)
    e.removal = Removal(e.instances, e.worlds, e.backups, e.trash, e.audit, lambda i: i in e.active)
    w = e.game / "saves" / "Alpha"
    (w / "region").mkdir(parents=True)
    (w / "level.dat").write_bytes(b"1")
    (w / "region" / "r.0.0.mca").write_bytes(b"r" * 5000)
    return e


def test_world_info_and_trash_flow(env):
    info = env.removal.world_info(env.inst["id"], "Alpha")
    assert info["size"] == 5001 and info["fits"] and info["backups"] == 0 and info["needs_confirm"]
    out = env.removal.remove_world(env.inst["id"], "Alpha", "trash")
    assert out["trash_id"] and not (env.game / "saves" / "Alpha").exists()
    env.trash.restore(out["trash_id"])
    assert (env.game / "saves" / "Alpha" / "level.dat").is_file()


def test_permanent_delete_is_audited_and_really_deletes(env):
    out = env.removal.remove_world(env.inst["id"], "Alpha", "permanent")
    assert out["trash_id"] == "" and not (env.game / "saves" / "Alpha").exists() and env.trash.list() == []
    assert any(e["action"] == "delete" and e["kind"] == "world" for e in env.audit.tail())


def test_a_backup_means_no_confirm_is_needed(env):
    from vortexmc.core.events import EventBus
    from vortexmc.core.tasks import Task
    env.backups.create_world(env.inst["id"], "Alpha", Task("b", EventBus()))
    info = env.removal.world_info(env.inst["id"], "Alpha")
    assert info["backups"] == 1 and not info["needs_confirm"]


def test_instance_removal_trash_then_restore_and_permanent(env):
    iid = env.inst["id"]
    info = env.removal.instance_info(iid)
    assert info["name"] == "Test" and info["needs_confirm"]
    out = env.removal.remove_instance(iid, "trash")
    assert env.instances.list()[0] == []
    env.trash.restore(out["trash_id"])
    assert env.instances.get(iid)["name"] == "Test"
    assert env.removal.remove_instance(iid, "permanent")["trash_id"] == "" and env.instances.list()[0] == []


def test_running_instances_and_bad_modes_are_refused(env):
    env.active.add(env.inst["id"])
    with pytest.raises(ValidationError, match="Stop the game"):
        env.removal.remove_instance(env.inst["id"], "trash")
    with pytest.raises(ValidationError, match="Stop the game"):
        env.removal.remove_world(env.inst["id"], "Alpha", "trash")
    env.active.clear()
    with pytest.raises(ValidationError):
        env.removal.remove_world(env.inst["id"], "Alpha", "shred")
    with pytest.raises(ValidationError):
        env.removal.remove_world(env.inst["id"], "../Alpha", "trash")


def test_too_big_for_the_trash_is_reported_not_deleted(env):
    big = env.game / "saves" / "Alpha" / "big.bin"
    big.write_bytes(b"z" * (257 * 1024 * 1024))
    info = env.removal.world_info(env.inst["id"], "Alpha")
    assert not info["fits"]
    with pytest.raises(TooBigForTrash):
        env.removal.remove_world(env.inst["id"], "Alpha", "trash")
    assert big.exists()
