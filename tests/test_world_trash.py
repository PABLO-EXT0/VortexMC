"""P10 world trash: put, countdown, purge timing and notices (fake clock), clock rollback, interrupted purge, tampered
metadata, restore conflicts, a missing instance, the size cap that never purges by itself, and the generic trash."""
import json
import os
import sys

import pytest

from vortexmc.core.errors import NotFoundError, ValidationError
from vortexmc.core.fsutil import write_json
from vortexmc.services.trash import Trash
from vortexmc.services.world_trash import NoInstance, WorldConflict
from worldmovefx import DAY, Env, env  # noqa: F401  (env is a fixture)


def trash_one(env, folder="World1", **kw):
    w = env.world(env.a, folder, **kw)
    return env.trash.put(env.a["id"], w)


def test_put_moves_the_world_and_records_when(env):
    item = trash_one(env, title="Cozy")
    assert not (env.saves(env.a) / "World1").exists()
    home = env.trash.root / item["id"]
    meta = json.loads((home / "meta.json").read_text())
    assert (home / "world" / "level.dat").is_file() and meta["state"] == "ready"
    assert meta["deleted_at"] == env.clock() and meta["purge_at"] == env.clock() + 7 * DAY
    assert meta["instance_id"] == env.a["id"] and meta["world_name"] == "Cozy" and meta["data_version"] == 4189
    row = env.trash.list()[0]
    assert row["seconds_left"] == 7 * DAY and row["instance_exists"] and row["world_name"] == "Cozy"
    assert any(e["action"] == "world_trash" for e in env.audit.tail())


def test_purge_timing_and_notices(env):
    a, b = trash_one(env, "A"), trash_one(env, "B")
    env.clock.advance(6 * DAY - 1)
    assert env.trash.tick()["purged"] == 0 and env.notices == []
    env.clock.advance(2)          # inside the last 24 hours: one notice each, never twice
    assert env.trash.tick()["warned"] == 2 and env.trash.tick()["warned"] == 0
    assert all("will be deleted tomorrow" in n[0] and n[1] == "warning" for n in env.notices)
    env.clock.advance(DAY - 2)
    assert env.trash.tick()["purged"] == 0
    env.clock.advance(1)
    assert env.trash.tick()["purged"] == 2 and env.trash.list() == []
    assert env.notices[-1][0] == "2 worlds were permanently deleted"
    assert not (env.trash.root / a["id"]).exists() and not (env.trash.root / b["id"]).exists()
    assert [e for e in env.audit.tail() if e["action"] == "world_purge" and e["reason"] == "expired"]


def test_next_event_drives_the_clock(env):
    from vortexmc.services.world_trash_clock import HOUR, next_wait
    assert env.trash.next_event() is None and next_wait(None, 0) == HOUR
    trash_one(env)
    assert env.trash.next_event() == env.clock() + 6 * DAY
    assert next_wait(env.clock() + 5, env.clock()) == 60 and next_wait(env.clock() + 3 * DAY, env.clock()) == HOUR


def test_launcher_closed_for_weeks_purges_on_next_start(env):
    trash_one(env)
    env.clock.advance(30 * DAY)
    assert env.trash.tick()["purged"] == 1 and env.notices[-1][0].endswith("was permanently deleted")


def test_clock_moved_backwards_never_purges_early(env):
    trash_one(env)
    env.clock.advance(-40 * DAY)
    assert env.trash.tick()["purged"] == 0
    assert env.trash.list()[0]["seconds_left"] == 7 * DAY      # never more than the setting
    env.clock.advance(40 * DAY + 7 * DAY - 10)
    assert env.trash.tick()["purged"] == 0


def test_retention_setting_is_clamped_and_applies_to_items(env):
    trash_one(env)
    env.cfg["keep_days"] = 99
    assert env.trash.retention == 30 * DAY
    env.cfg["keep_days"] = 1
    env.clock.advance(DAY)
    assert env.trash.tick()["purged"] == 1


def test_dev_override_only_outside_a_frozen_build(env, monkeypatch):
    monkeypatch.setenv("VORTEX_WORLD_TRASH_SECONDS", "120")
    assert env.trash.retention == 120
    monkeypatch.setattr(sys, "frozen", True, raising=False)
    assert env.trash.retention == 7 * DAY


def test_interrupted_purge_is_finished(env):
    item = trash_one(env)
    os.replace(env.trash.root / item["id"], env.trash.root / f".purging-{item['id']}")
    assert env.trash.list() == []
    env.trash.tick()
    assert not (env.trash.root / f".purging-{item['id']}").exists()


def test_interrupted_move_in_is_rolled_back_or_adopted(env):
    item = trash_one(env)
    home = env.trash.root / item["id"]
    (home / "world.part").mkdir()
    (home / "meta.json").write_text("{broken")
    env.trash.recover()
    assert not (home / "world.part").exists()
    meta = json.loads((home / "meta.json").read_text())
    assert meta["reason"] == "adopted" and meta["world_name"] == "My World"


def test_purge_never_leaves_the_trash_folder(env, tmp_path):
    outside = tmp_path / "precious"
    (outside / "keep").mkdir(parents=True)
    item = trash_one(env)
    meta = json.loads((env.trash.root / item["id"] / "meta.json").read_text())
    meta.update(rel="../../../precious", folder="../../precious", instance_id="../../x")
    write_json(env.trash.root / item["id"] / "meta.json", meta)
    try:
        os.symlink(outside, env.trash.root / "0123456789ab", target_is_directory=True)
    except OSError:
        pytest.skip("symlinks not available")
    env.clock.advance(8 * DAY)
    env.trash.tick()
    env.trash.empty()
    with pytest.raises(ValidationError):
        env.trash.purge(["0123456789ab"])
    with pytest.raises(ValidationError):
        env.trash.purge(["../../precious"])
    assert (outside / "keep").is_dir()


def test_tampered_metadata_never_steers_a_restore(env):
    item = trash_one(env)
    meta_file = env.trash.root / item["id"] / "meta.json"
    meta = json.loads(meta_file.read_text())
    meta.update(instance_id="../../evil", folder="../../../etc/x", rel="/etc/passwd", deleted_at="soon")
    write_json(meta_file, meta)
    with pytest.raises(NoInstance):
        env.trash.restore(item["id"])
    out = env.trash.restore(item["id"], env.b["id"])
    assert out["name"] == "_.._.._etc_x" and (env.saves(env.b) / out["name"] / "level.dat").is_file()


def test_restore_conflicts_ask_rename_replace(env):
    first = trash_one(env, title="Old one")
    env.world(env.a, "World1", title="Newer one")
    with pytest.raises(WorldConflict):
        env.trash.restore(first["id"])
    out = env.trash.restore(first["id"], "", "rename")
    assert out["name"] == "World1 (2)" and out["renamed"]
    again = env.trash.put(env.a["id"], env.saves(env.a) / "World1")
    env.world(env.a, "World1", title="Third")
    out = env.trash.restore(again["id"], "", "replace")
    assert out["name"] == "World1" and out["replaced_trash_id"]
    assert [(r["world_name"], r["reason"]) for r in env.trash.list()] == [("Third", "replace")]


def test_missing_original_instance_asks_for_one(env):
    item = trash_one(env)
    env.instances.delete(env.a["id"])
    assert env.trash.list()[0]["instance_exists"] is False
    with pytest.raises(NoInstance):
        env.trash.restore(item["id"])
    assert env.trash.restore(item["id"], env.b["id"])["instance_id"] == env.b["id"]


def test_running_instance_and_bad_ids_are_refused(env):
    item = trash_one(env)
    env.active.add(env.a["id"])
    with pytest.raises(ValidationError, match="Stop the game"):
        env.trash.restore(item["id"])
    for bad in ("", "x" * 40, "../x", None):
        with pytest.raises((ValidationError, NotFoundError)):
            env.trash.restore(bad)


def test_size_cap_warns_and_never_purges(env, monkeypatch):
    from vortexmc.services.world_trash import WorldTrash
    trash_one(env, "A")
    trash_one(env, "B")
    monkeypatch.setattr(WorldTrash, "cap_bytes", property(lambda self: 6000))
    assert env.trash.would_overflow(5000)["over"]
    st = env.trash.stats()
    assert st["over_by"] > 0 and len(st["early"]) == 1
    assert env.trash.tick()["purged"] == 0 and len(env.trash.list()) == 2
    assert any("over its size limit" in n[0] for n in env.notices)


def test_across_volumes_copies_verifies_then_deletes(env):
    env.same = False
    w = env.world(env.a)
    item = env.trash.put(env.a["id"], w)
    assert not w.exists() and (env.trash.root / item["id"] / "world" / "region" / "r.0.0.mca").stat().st_size == 5000


def test_half_deleted_source_is_finished_only_when_it_is_part_of_the_copy(env):
    item = trash_one(env)
    home = env.trash.root / item["id"]
    meta = json.loads((home / "meta.json").read_text())
    left = env.saves(env.a) / "World1"
    (left / "region").mkdir(parents=True)
    (left / "region" / "r.0.0.mca").write_bytes(b"\x01" * 5000)
    write_json(home / "meta.json", {**meta, "source_pending": {"instance_id": env.a["id"], "folder": "World1"}})
    env.trash.recover()
    assert not left.exists()
    (left / "new").mkdir(parents=True)
    (left / "new" / "player.dat").write_bytes(b"mine")
    write_json(home / "meta.json", {**meta, "source_pending": {"instance_id": env.a["id"], "folder": "World1"}})
    env.trash.recover()
    assert (left / "new" / "player.dat").is_file()


def test_generic_trash_leaves_the_world_trash_alone(env):
    item = trash_one(env)
    generic = Trash(env.paths, env.audit, lambda: {"keep_days": 1, "max_mb": 256})
    assert generic.list() == []
    os.utime(env.trash.root, (0, 0))
    generic.enforce()
    generic.empty()
    assert (env.trash.root / item["id"] / "world").is_dir()


def test_removal_sends_worlds_to_the_world_trash(env):
    from vortexmc.services.removal import Removal
    generic = Trash(env.paths, env.audit, lambda: {"keep_days": 7, "max_mb": 256})
    removal = Removal(env.instances, env.worlds, env.backups, generic, env.audit, lambda i: i in env.active, env.trash)
    env.world(env.a)
    info = removal.world_info(env.a["id"], "World1")
    assert info["fits"] and info["world_trash"] and info["keep_days"] == 7 and not info["over_cap"]
    for mode in ("trash", "permanent"):
        env.world(env.a, "W" + mode)
        out = removal.remove_world(env.a["id"], "W" + mode, mode)
        assert out["world_trash"] and out["mode"] == "trash"
    assert len(env.trash.list()) == 2
