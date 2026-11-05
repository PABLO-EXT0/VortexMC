"""Import from other launchers: the copy, the Modrinth lookup, move, cancel, and hostile sources."""
import hashlib
import json
import os
import sys

import pytest

from importfx import JAR, OTHER_JAR, SECRET, FakeMojang, game_files, install, official, only, prism_instance, rig, tree_state, write  # noqa: F401
from vortexmc.core.errors import ConfirmRequired, NotFoundError, TaskCancelled, ValidationError
from vortexmc.core.events import EventBus
from vortexmc.core.sourcetree import copy_source_file, is_credential_name, walk_source
from vortexmc.core.tasks import Task
from vortexmc.services import import_tree
from vortexmc.services.provenance import Provenance

symlinks = pytest.mark.skipif(sys.platform == "win32", reason="needs symlinks")


# --- installing ---
def test_install_needs_a_review_and_a_confirm(rig, tmp_path):
    sid = only(rig, prism_instance(tmp_path / "p"))["id"]
    with pytest.raises(ValidationError, match="Review"):
        rig.imp.prepare_install(sid, {"confirmed": True})
    rig.imp.review(sid)
    with pytest.raises(ConfirmRequired):
        rig.imp.prepare_install(sid, {"confirmed": False})
    with pytest.raises(NotFoundError):
        rig.imp.prepare_install("0" * 16, {"confirmed": True})


def test_copy_maps_everything_and_leaves_the_source_alone(rig, tmp_path):
    folder = prism_instance(tmp_path / "p")
    before = tree_state(folder)
    sid = only(rig, folder)["id"]
    rig.imp.review(sid)
    instance, result = install(rig, sid, use_args=True)
    assert tree_state(folder) == before
    made, game = rig.instances.get(instance["id"]), rig.instances.game_dir(instance["id"])
    assert (made["mc_version"], made["loader"], made["loader_version"], made["memory_mb"], made["width"], made["height"]) == ("1.21.1", "fabric", "0.16.9", 6144, 1280, 720)
    assert made["jvm_args"] == '-Xss4M -Dfoo="bar baz"' and not made["java_path"]
    assert (game / "mods" / "a.jar").read_bytes() == JAR and (game / "mods" / "b.jar.disabled").read_bytes() == OTHER_JAR
    for rel in ("config/sodium.json", "saves/World/level.dat", "resourcepacks/p.zip", "shaderpacks/s.zip", "options.txt", "servers.dat"):
        assert (game / rel).is_file()
    assert not (game / "screenshots").exists() and not (game / "mods" / ".index").exists() and not (game / "saves" / "World" / "session.lock").exists()
    assert rig.store.read(instance["id"]) == {} and result["files"] == 8 and result["moved"] == 0
    assert '"import"' in (rig.paths.root / "audit.log").read_text()


def test_official_import_takes_no_launcher_files(rig, tmp_path):
    mc = official(tmp_path / ".minecraft")
    before = tree_state(mc)
    found = {s["name"]: s for s in rig.imp.add_folder(mc)["sources"]}
    sid = found["Fabric"]["id"]
    rig.imp.review(sid)
    instance, _ = install(rig, sid, categories=["mods", "config", "saves", "resourcepacks", "shaderpacks", "options", "servers", "screenshots"])
    game = rig.instances.game_dir(instance["id"])
    names = {p.name for p in game.iterdir()}
    assert names == {"mods", "config", "saves", "resourcepacks", "shaderpacks", "options.txt", "servers.dat", "screenshots"}
    assert not any(SECRET.encode() in p.read_bytes() for p in game.rglob("*") if p.is_file())
    assert tree_state(mc) == before
    made = rig.instances.get(instance["id"])
    assert made["memory_mb"] == 3072 and not made["jvm_args"] and not made["java_path"]        # args and Java need their own yes


def test_java_and_args_need_their_own_tick_and_are_audited(rig, tmp_path):
    java = write(tmp_path / "jdk" / "java", "x")
    profiles = {"a": {"name": "P", "lastVersionId": "1.21.1", "javaArgs": "-XX:+UseG1GC", "javaDir": str(java)}}
    mc = official(tmp_path / "mc", profiles=profiles)
    sid = only(rig, mc)["id"]
    rig.imp.review(sid)
    instance, _ = install(rig, sid, use_java=True, use_args=True)
    made = rig.instances.get(instance["id"])
    assert made["java_path"] == str(java) and made["jvm_args"] == "-XX:+UseG1GC"
    log = (rig.paths.root / "audit.log").read_text()
    assert "java_path_change" in log and "jvm_args_change" in log


def test_lookup_is_opt_in_sends_only_hashes_and_tracks_updates(rig, tmp_path):
    sid = only(rig, prism_instance(tmp_path / "p"))["id"]
    rig.imp.review(sid)
    install(rig, sid)
    assert rig.modrinth.asked == []                                          # off unless ticked
    sid = only(rig, prism_instance(tmp_path / "q"))["id"]
    rig.imp.review(sid)
    instance, result = install(rig, sid, identify=True)
    assert sorted(rig.modrinth.asked[0]) == sorted(hashlib.sha1(b).hexdigest() for b in (JAR, OTHER_JAR))
    records = rig.store.read(instance["id"])
    assert set(records) == {"mods/a.jar"} and records["mods/a.jar"]["project_id"] == "AANobbMI" and records["mods/a.jar"]["title"] == "Title AANobbMI"
    assert result["identified"] == 1 and result["checked"] == 2              # the unasked "ffff" answer was ignored
    states = Provenance(rig.instances, rig.store).states(instance["id"], ["mods/a.jar", "mods/b.jar"])
    assert states["mods/a.jar"]["state"] == "verified" and states["mods/b.jar"]["state"] == "manual"


def test_a_failed_lookup_keeps_the_import(rig, tmp_path):
    rig.modrinth.fail = True
    sid = only(rig, prism_instance(tmp_path / "p"))["id"]
    rig.imp.review(sid)
    instance, result = install(rig, sid, identify=True)
    assert result["lookup_failed"] and (rig.instances.game_dir(instance["id"]) / "mods" / "a.jar").is_file()


def test_move_deletes_only_what_was_copied_and_only_at_the_end(rig, tmp_path):
    folder = prism_instance(tmp_path / "p")
    sid = only(rig, folder)["id"]
    rig.imp.review(sid)
    instance, result = install(rig, sid, move=True, categories=["mods", "options"])
    game = folder / "minecraft"
    assert not (game / "mods" / "a.jar").exists() and not (game / "options.txt").exists() and result["moved"] == 3
    assert (game / "saves" / "World" / "level.dat").is_file() and (folder / "instance.cfg").is_file() and (game / "mods" / ".index" / "a.pw.toml").is_file()
    assert (rig.instances.game_dir(instance["id"]) / "mods" / "a.jar").read_bytes() == JAR


def test_move_keeps_a_file_that_changed_during_the_import(rig, tmp_path):
    folder = prism_instance(tmp_path / "p")
    sid = only(rig, folder)["id"]
    rig.imp.review(sid)
    write(folder / "minecraft" / "options.txt", "fov:90 changed after the review")
    _, result = install(rig, sid, move=True, categories=["options"])
    assert result["kept"] == 1 and (folder / "minecraft" / "options.txt").is_file()


def test_cancel_removes_the_instance_and_touches_nothing(rig, tmp_path):
    folder = prism_instance(tmp_path / "p")
    before = tree_state(folder)
    sid = only(rig, folder)["id"]
    rig.imp.review(sid)
    instance, run = rig.imp.prepare_install(sid, {"confirmed": True, "categories": None, "move": True})
    task = Task("import", EventBus())
    task._cancel.set()
    with pytest.raises(TaskCancelled):
        run(task)
    assert tree_state(folder) == before and rig.instances.list()[0] == [] and not list(rig.paths.tmp_dir.glob("import-*"))


def test_disk_check_comes_first(rig, tmp_path, monkeypatch):
    sid = only(rig, prism_instance(tmp_path / "p"))["id"]
    monkeypatch.setattr("shutil.disk_usage", lambda _: type("U", (), {"free": 10})())
    assert rig.imp.review(sid)["disk"]["ok"] is False
    with pytest.raises(ValidationError) as e:
        rig.imp.prepare_install(sid, {"confirmed": True, "categories": None})
    assert e.value.details["needs"] == "disk" and rig.instances.list()[0] == []


def test_unknown_categories_are_refused(rig, tmp_path):
    sid = only(rig, prism_instance(tmp_path / "p"))["id"]
    rig.imp.review(sid)
    with pytest.raises(ValidationError, match="Unknown"):
        rig.imp.prepare_install(sid, {"confirmed": True, "categories": ["libraries"]})
    with pytest.raises(ValidationError, match="at least one"):
        rig.imp.prepare_install(sid, {"confirmed": True, "categories": []})


def test_own_instances_are_not_a_source(rig):
    made = rig.instances.create("Mine", "1.21.1")
    write(rig.instances.game_dir(made["id"]) / "options.txt", "x")
    with pytest.raises(ValidationError):
        rig.imp.add_folder(rig.instances.game_dir(made["id"]))


# --- hostile sources ---
@symlinks
def test_links_are_listed_never_followed(rig, tmp_path):
    outside = write(tmp_path / "outside" / "private.txt", "my diary")
    folder = prism_instance(tmp_path / "p")
    game = folder / "minecraft"
    os.symlink(outside, game / "config" / "stolen.txt")
    os.symlink(outside.parent, game / "saves" / "linked-world")
    os.symlink(outside.parent, game / "resourcepacks" / "inner")
    (game / "shaderpacks").rename(tmp_path / "moved")
    os.symlink(tmp_path / "moved", game / "shaderpacks")
    sid = only(rig, folder)["id"]
    r = rig.imp.review(sid)
    assert r["link_count"] == 4 and "shaderpacks" in r["links"] and "shaderpacks" not in {c["id"] for c in r["categories"]}
    instance, _ = install(rig, sid)
    game2 = rig.instances.game_dir(instance["id"])
    assert not any(b"diary" in p.read_bytes() for p in game2.rglob("*") if p.is_file()) and not any(p.is_symlink() for p in game2.rglob("*"))


@symlinks
def test_a_folder_swapped_for_a_link_after_the_review_stops_the_import(rig, tmp_path):
    write(tmp_path / "outside" / "a.jar", "evil")
    folder = prism_instance(tmp_path / "p")
    sid = only(rig, folder)["id"]
    rig.imp.review(sid)
    game = folder / "minecraft"
    (game / "mods").rename(game / "mods.old")
    os.symlink(tmp_path / "outside", game / "mods")
    with pytest.raises(ValidationError):
        install(rig, sid)
    assert rig.instances.list()[0] == []


@symlinks
def test_a_file_swapped_for_a_link_is_refused(tmp_path):
    root = tmp_path / "r"
    write(root / "x.txt", "ok")
    target = write(root / "real.txt", "inside")
    (root / "x.txt").unlink()
    os.symlink(target, root / "x.txt")
    with pytest.raises(ValidationError):
        copy_source_file(root, "x.txt", tmp_path / "out.txt")
    assert not (tmp_path / "out.txt").exists()


@symlinks
def test_pipes_are_left_out_not_read(rig, tmp_path):
    folder = prism_instance(tmp_path / "p")
    os.mkfifo(folder / "minecraft" / "config" / "pipe")
    r = rig.imp.review(only(rig, folder)["id"])
    assert any("cannot be imported" in p["message"] for p in r["problems"])


@symlinks
def test_a_link_as_metadata_is_not_read(rig, tmp_path):
    outside = write(tmp_path / "secret.json", json.dumps({"components": [{"uid": "net.minecraft", "version": "1.21.1"}], "formatVersion": 1}))
    folder = tmp_path / "p"
    game_files(folder / "minecraft")
    write(folder / "instance.cfg", "name=x\n")
    os.symlink(outside, folder / "mmc-pack.json")
    assert "does not name a Minecraft version" in only(rig, folder)["problem"]


@pytest.mark.parametrize("vid", ["../../../secret", "..\\..\\secret", "/etc/passwd", "a/../../b"])
def test_traversal_in_a_version_id_never_leaves_versions(rig, tmp_path, vid):
    write(tmp_path / "secret" / "secret.json", json.dumps({"libraries": [{"name": "net.fabricmc:fabric-loader:6.6.6"}]}))
    mc = official(tmp_path / "base" / "mc", profiles={"a": {"name": "P", "lastVersionId": vid}})
    s = rig.imp.add_folder(mc)["sources"]
    assert s[0]["loader"] != "fabric"


@pytest.mark.parametrize("gamedir,why", [("../../outside", "not a safe path"), ("/does/not/exist", "no longer exists")])
def test_bad_game_directories_are_explained(rig, tmp_path, gamedir, why):
    mc = official(tmp_path / "mc", profiles={"a": {"name": "P", "lastVersionId": "1.21.1", "gameDir": gamedir}})
    assert why in rig.imp.add_folder(mc)["sources"][0]["problem"]


def test_credentials_are_skipped_by_name_at_any_depth(rig, tmp_path, monkeypatch):
    folder = prism_instance(tmp_path / "p")
    game = folder / "minecraft"
    for rel in ("config/accounts.json", "config/ias.json", "config/deep/launcher_msa_credentials.bin", "config/my_token.txt", "config/oauth_credentials.json"):
        write(game / rel, SECRET)
    sid = only(rig, folder)["id"]
    r = rig.imp.review(sid)
    assert any("sign-in" in p["message"] for p in r["problems"]) and "accounts" not in json.dumps(r["left_out"])
    instance, _ = install(rig, sid)
    assert not any(SECRET.encode() in p.read_bytes() for p in rig.instances.game_dir(instance["id"]).rglob("*") if p.is_file())
    assert is_credential_name("launcher_accounts_microsoft_store.json") and not is_credential_name("sodium-options.json")


def test_caps_stop_a_huge_source_with_a_message(rig, tmp_path, monkeypatch):
    folder = prism_instance(tmp_path / "p")
    import vortexmc.core.sourcetree as st
    with pytest.raises(ValidationError, match="too many"):
        walk_source(folder / "minecraft", ["mods", "saves"], max_files=1)
    with pytest.raises(ValidationError, match="too much"):
        walk_source(folder / "minecraft", ["mods"], max_bytes=1)
    with pytest.raises(ValidationError, match="too large"):
        walk_source(folder / "minecraft", ["mods"], max_member=1)
    monkeypatch.setattr(st, "MAX_DEPTH", 2)
    deep = write(folder / "minecraft" / "config" / "a" / "b" / "c" / "d.txt")
    assert deep.exists()
    assert "config/a/b" in walk_source(folder / "minecraft", ["config"]).odd


def test_a_sparse_giant_is_refused_before_any_copy(rig, tmp_path, monkeypatch):
    folder = prism_instance(tmp_path / "p")
    with open(folder / "minecraft" / "saves" / "World" / "huge.mca", "wb") as f:
        f.truncate(5 * 1024 ** 3)                  # 5 GiB of nothing, over the one-file cap
    with pytest.raises(ValidationError, match="too large"):
        rig.imp.review(only(rig, folder)["id"])


def test_hostile_instance_cfg_values_stay_plain_text(rig, tmp_path):
    cfg = 'name=<img src=x onerror=alert(1)>\nOverrideMemory=true\nMaxMemAlloc=99999999999\nOverrideWindow=true\nMinecraftWinWidth=-5\nMinecraftWinHeight=abc\n'
    r = rig.imp.review(only(rig, prism_instance(tmp_path / "p", cfg=cfg))["id"])
    assert r["memory_mb"] == 4096 and r["width"] == r["height"] == 0 and r["name"].startswith("<img")   # the UI only makes text nodes


def test_unusable_file_names_are_left_out(rig, tmp_path):
    if sys.platform == "win32":
        pytest.skip("cannot be created")
    folder = prism_instance(tmp_path / "p")
    write(folder / "minecraft" / "config" / "bad:name?.json", "x")
    walked = import_tree.scan(folder / "minecraft")
    assert any("bad:name" in o for o in walked["odd"])


# --- bridge ---
def test_bridge_validates_and_takes_no_paths(ctx, tmp_path, monkeypatch):
    from vortexmc.api import Api
    api = Api(ctx)
    api._game.importers.places = lambda: [("prism", prism_instance(tmp_path / "data" / "instances" / "one").parent.parent)]
    api._game.importers.mojang = FakeMojang()
    listed = api.list_import_sources()["data"]["sources"]
    assert listed[0]["name"] == "Create pack" and "root" not in listed[0] and "mapped" not in listed[0]
    for call in (lambda: api.review_source_import(str(tmp_path)), lambda: api.review_source_import(5), lambda: api.install_source_import("x", "no"),
                 lambda: api.install_source_import(listed[0]["id"], {"categories": "mods"}), lambda: api.install_source_import(listed[0]["id"], {"categories": [], "name": "x" * 99}),
                 lambda: api.install_source_import(listed[0]["id"], {"categories": ["mods"], "confirmed": True}), lambda: api.pick_import_folder()):
        res = call()
        assert res["ok"] is False and res["error"]["code"] != "internal", res
    assert api.review_source_import(listed[0]["id"])["data"]["name"] == "Create pack"
    assert api.install_source_import(listed[0]["id"], {"categories": ["mods"]})["error"]["code"] == "confirm_required"     # the flag must be literally true
    res = api.install_source_import(listed[0]["id"], {"categories": ["mods"], "confirmed": True})
    assert res["ok"], res
    assert api._ctx.tasks.get(res["data"]["task"]["id"]) is not None
    assert api.discard_source_import(listed[0]["id"])["ok"]
