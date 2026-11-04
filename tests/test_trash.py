"""Trash: move, restore, never overwrite, expiry, size cap, path safety, audit, and the removal flows around it."""
import json
import os
import time

import pytest

from vortexmc.core.audit import AuditLog
from vortexmc.core.errors import FileSystemError, NotFoundError, ValidationError
from vortexmc.core.events import EventBus
from vortexmc.core.paths import Paths
from vortexmc.core.fsutil import write_json
from vortexmc.services.instances import Instances
from vortexmc.services.trash import Trash, TooBigForTrash, TrashConflict, tree_size


class Env:
    def __init__(self, tmp_path, keep_days=7, max_mb=512):
        self.paths = Paths(tmp_path / "home")
        self.paths.ensure()
        self.cfg = {"keep_days": keep_days, "max_mb": max_mb}
        self.audit = AuditLog(self.paths.audit_file)
        self.active = set()
        self.bus = EventBus()
        self.events = []
        self.bus.subscribe(lambda n, d: self.events.append(d), "trash")
        self.trash = Trash(self.paths, self.audit, lambda: self.cfg, self.bus, lambda i: i in self.active)
        self.instances = Instances(self.paths.instances_dir)
        self.inst = self.instances.create("Test", "1.21.1")
        self.game = self.instances.game_dir(self.inst["id"])

    def file(self, rel, data=b"x" * 100):
        p = self.game / rel
        p.parent.mkdir(parents=True, exist_ok=True)
        p.write_bytes(data)
        return p


@pytest.fixture
def env(tmp_path):
    return Env(tmp_path)


def put(env, p, **kw):
    return env.trash.put(kind=kw.pop("kind", "file"), source=p, label=p.name, instance_id=env.inst["id"], **kw)


def test_put_moves_the_file_and_lists_it_with_original_path_and_size(env):
    p = env.file("mods/a.jar", b"abc" * 50)
    item = put(env, p, kind="mod")
    assert not p.exists()
    assert item["size"] == 150 and item["original"].endswith("minecraft/mods/a.jar") and item["original"].startswith("instances/")
    assert not os.path.isabs(item["original"])      # no absolute paths reach the UI
    assert env.trash.list()[0]["id"] == item["id"] and env.events[-1]["count"] == 1


def test_restore_puts_it_back_and_never_overwrites(env):
    p = env.file("mods/a.jar", b"old")
    item = put(env, p)
    env.file("mods/a.jar", b"new")                   # the name was taken in the meantime
    with pytest.raises(TrashConflict) as e:
        env.trash.restore(item["id"])
    assert p.read_bytes() == b"new" and env.trash.list()           # nothing changed, still in the trash
    done = env.trash.restore(item["id"], "copy")
    assert done["renamed"] and (p.parent / "a (restored).jar").read_bytes() == b"old" and p.read_bytes() == b"new"
    assert env.trash.list() == []
    with pytest.raises(NotFoundError):
        env.trash.restore(item["id"])


def test_restore_a_folder_and_an_instance(env):
    world = env.game / "saves" / "W"
    (world / "region").mkdir(parents=True)
    (world / "level.dat").write_bytes(b"1")
    item = put(env, world, kind="world")
    assert item["is_dir"] and not world.exists()
    env.trash.restore(item["id"])
    assert (world / "level.dat").is_file()
    folder = env.instances._dir(env.inst["id"])
    inst = env.trash.put(kind="instance", source=folder, label="Test", instance_id=env.inst["id"])
    assert env.instances.list()[0] == []
    env.trash.restore(inst["id"])
    assert env.instances.get(env.inst["id"])["name"] == "Test"


def test_restore_refused_when_its_instance_is_gone_or_running(env):
    item = put(env, env.file("mods/a.jar"))
    env.active.add(env.inst["id"])
    with pytest.raises(ValidationError, match="Stop the game"):
        env.trash.restore(item["id"])
    env.active.clear()
    import shutil
    shutil.rmtree(env.instances._dir(env.inst["id"]))
    with pytest.raises(NotFoundError, match="no longer exists"):
        env.trash.restore(item["id"])


def test_a_tampered_meta_path_cannot_escape(env):
    item = put(env, env.file("mods/a.jar"))
    meta_file = env.paths.trash_dir / item["id"] / "meta.json"
    for bad in ("../../outside.jar", "instances/../../outside.jar", "/etc/passwd", "backups/x/y.zip", "C:/Windows/x.dll"):
        meta = json.loads(meta_file.read_text())
        meta["rel"] = bad
        write_json(meta_file, meta)
        with pytest.raises(ValidationError):
            env.trash.restore(item["id"], "copy")
    assert (env.paths.trash_dir / item["id"] / "item").exists()
    assert not (env.paths.root.parent / "outside.jar").exists()


def test_bad_ids_and_outside_sources_are_refused(env, tmp_path):
    for bad in ("../x", "", "a b", 5, None):
        with pytest.raises(ValidationError):
            env.trash.restore(bad)
    outside = tmp_path / "elsewhere.txt"
    outside.write_text("x")
    with pytest.raises(ValidationError, match="inside"):
        env.trash.put(kind="file", source=outside, label="x")
    with pytest.raises(ValidationError):
        env.trash.put(kind="file", source=env.paths.root / "config.json", label="x")    # not under instances/
    with pytest.raises(ValidationError):
        env.trash.put(kind="bogus", source=env.file("a.txt"), label="x")


@pytest.mark.skipif(os.name == "nt", reason="symlinks need privileges on Windows")
def test_links_are_never_moved(env, tmp_path):
    target = tmp_path / "secret.txt"
    target.write_text("s")
    link = env.game / "mods" / "link.jar"
    link.parent.mkdir(parents=True)
    link.symlink_to(target)
    with pytest.raises(ValidationError, match="Links"):
        put(env, link)
    assert target.read_text() == "s"


def test_expired_items_are_purged_and_fresh_ones_kept(env):
    old, new = put(env, env.file("a.bin")), put(env, env.file("b.bin"))
    meta_file = env.paths.trash_dir / old["id"] / "meta.json"
    meta = json.loads(meta_file.read_text())
    meta["trashed_at"] = time.time() - 8 * 86400
    write_json(meta_file, meta)
    assert env.trash.enforce() == 1
    assert [i["id"] for i in env.trash.list()] == [new["id"]]
    assert any(e["action"] == "purge" and e["reason"] == "expired" for e in env.audit.tail())


def test_size_cap_purges_oldest_first_and_spares_the_new_item(tmp_path):
    env = Env(tmp_path, max_mb=256)
    mb = 1024 * 1024
    ids = []
    for n in range(3):
        ids.append(put(env, env.file(f"f{n}.bin", b"z" * (100 * mb)))["id"])   # 3 x 100 MB against a 256 MB cap
        time.sleep(0.01)
    left = [i["id"] for i in env.trash.list()]
    assert ids[0] not in left and ids[1] in left and ids[2] in left
    assert env.trash.stats()["size"] <= 256 * mb


def test_an_item_bigger_than_the_cap_is_refused_without_moving_it(tmp_path):
    env = Env(tmp_path, max_mb=256)
    big = env.file("big.bin", b"z" * (257 * 1024 * 1024))
    with pytest.raises(TooBigForTrash):
        put(env, big)
    assert big.exists() and env.trash.list() == []


def test_purge_and_empty_delete_for_good_and_are_audited(env):
    a, b = put(env, env.file("a.bin")), put(env, env.file("b.bin"))
    env.trash.purge(a["id"])
    assert not (env.paths.trash_dir / a["id"]).exists() and len(env.trash.list()) == 1
    assert env.trash.empty() == 1 and env.trash.list() == []
    actions = [e["action"] for e in env.audit.tail(20)]
    assert actions.count("trash") == 2 and "purge" in actions and "empty" in actions


def test_every_action_is_audited_without_absolute_paths(env):
    item = put(env, env.file("mods/a.jar"), kind="mod")
    env.trash.restore(item["id"])
    text = env.paths.audit_file.read_text()
    assert '"action":"trash"' in text and '"action":"restore"' in text and str(env.paths.root) not in text


def test_orphan_folders_without_meta_are_swept_when_old(env):
    orphan = env.paths.trash_dir / "deadbeef"
    orphan.mkdir()
    (orphan / "item").write_text("x")
    os.utime(orphan, (time.time() - 7200, time.time() - 7200))
    env.trash.enforce()
    assert not orphan.exists()


def test_tree_size_counts_files_and_stops_early(tmp_path):
    (tmp_path / "d").mkdir()
    (tmp_path / "d" / "a").write_bytes(b"1" * 10)
    (tmp_path / "b").write_bytes(b"1" * 5)
    assert tree_size(tmp_path) == 15 and tree_size(tmp_path / "missing") == 0


def test_audit_log_trims_and_survives_odd_values(tmp_path, monkeypatch):
    from vortexmc.core import audit as audit_mod
    log = AuditLog(tmp_path / "a.log")
    monkeypatch.setattr(audit_mod, "MAX_LINES", 5)
    monkeypatch.setattr(audit_mod, "TRIM_AT", 8)
    for n in range(20):
        log.record("x", n=n, text="line\nbreak" * 50, obj=object())
    lines = (tmp_path / "a.log").read_text().splitlines()
    assert len(lines) <= 8 and all(json.loads(line)["text"].count("\n") == 0 for line in lines)
    assert log.tail(3)[0]["n"] == 19
