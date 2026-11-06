"""M11: NBT, worlds, backups and restores, screenshots (and the UI server route), the server list and its ping."""
import gzip
import urllib.error
import urllib.request
import zipfile

import pytest

from vortexmc.api import Api
from vortexmc.core import nbt
from vortexmc.core.errors import TaskCancelled, ValidationError, VortexError
from vortexmc.core.uiserver import UIServer
from vortexmc.core.paths import ui_dir
from worldfx import FakeTask, game, inst, level, make_world, png  # noqa: F401  (game, inst are fixtures)


# --- NBT ---
def test_nbt_round_trip_keeps_types():
    root = {"a": nbt.Byte(1), "b": nbt.Short(2), "c": 3, "d": nbt.Long(4), "e": nbt.Float(1.5), "f": 2.5, "g": "héllo",
            "h": nbt.NbtList([{"x": 1}, {"x": 2}], 10), "i": nbt.IntArray([1, 2]), "j": nbt.LongArray([5]), "k": nbt.ByteArray(b"ab")}
    name, back = nbt.loads(nbt.dumps("root", root))
    assert name == "root" and back == root
    assert type(back["a"]) is nbt.Byte and type(back["c"]) is int and type(back["d"]) is nbt.Long


def test_nbt_reads_gzip_and_refuses_hostile_data():
    assert nbt.loads(gzip.compress(nbt.dumps("", {"a": 1})))[1] == {"a": 1}
    for bad in (b"", b"\x0a", b"\x01\x00\x00", b"\x0a\x00\x00\x09\x00\x00\x7f\xff\xff\xff", b"\x1f\x8bnotgzip"):
        with pytest.raises(ValidationError):
            nbt.loads(bad)
    deep = b"\x0a\x00\x00" + (b"\x0a\x00\x01a" * 100) + b"\x00" * 101
    with pytest.raises(ValidationError):
        nbt.loads(deep)
    bomb = gzip.compress(b"\x0a\x00\x00" + b"\x00" * (nbt.MAX_BYTES + 10))
    with pytest.raises(ValidationError):
        nbt.loads(bomb)


# --- worlds ---
def test_world_list_reads_level_dat(game, inst):
    make_world(game, inst, "World1", title="Alpha", mode=0, hardcore=1)
    make_world(game, inst, "Old", title="Beta", played=1_600_000_000_000)
    bad = game.instances.game_dir(inst["id"]) / "saves" / "Broken"
    bad.mkdir()
    (bad / "level.dat").write_bytes(b"junk")
    (game.instances.game_dir(inst["id"]) / "saves" / "NotAWorld").mkdir()
    rows = game.worlds.list(inst["id"])
    assert [r["folder"] for r in rows] == ["World1", "Old", "Broken"]
    first = rows[0]
    assert first["title"] == "Alpha" and first["mode"] == "Survival" and first["hardcore"] and first["version"] == "1.21.4"
    assert first["size"] >= 5000 and first["size_exact"] and first["icon"] == ""
    assert rows[2]["damaged"] and rows[2]["title"] == "Broken"


def test_world_icon_must_be_a_png(game, inst):
    w = make_world(game, inst)
    (w / "icon.png").write_bytes(b"<svg onload=alert(1)>")
    assert game.worlds.list(inst["id"])[0]["icon"] == ""
    (w / "icon.png").write_bytes(b"\x89PNG\r\n\x1a\n" + b"0" * 20)
    assert game.worlds.list(inst["id"])[0]["icon"].startswith("data:image/png;base64,")


def test_world_names_from_the_ui_are_contained(game, inst):
    make_world(game, inst)
    for bad in ("../World1", "..", "a/b", "a\\b", "", None, 5, "C:evil", "nope"):
        with pytest.raises(ValidationError):
            game.worlds.path(inst["id"], bad)
    assert game.worlds.path(inst["id"], "World1").name == "World1"


def test_horizon_shares_the_worlds_list_but_not_the_server_list(game):
    h = game.instances.create("H", "26.3", kind="horizon")
    make_world(game, h)
    assert [w["folder"] for w in game.worlds.list(h["id"])] == ["World1"]
    with pytest.raises(ValidationError):
        game.servers.list(h["id"])


# --- backups ---
def test_world_backup_and_restore_never_overwrites(game, inst):
    w = make_world(game, inst)
    res = game.backups.create_world(inst["id"], "World1", FakeTask())
    rows = game.backups.list(inst["id"])
    assert [r["id"] for r in rows] == [res["id"]] and rows[0]["kind"] == "world" and rows[0]["world"] == "World1"
    with zipfile.ZipFile(game.backups.folder(inst["id"]) / f"{res['id']}.zip") as z:
        names = z.namelist()
    assert "World1/level.dat" in names and "World1/region/r.0.0.mca" in names and not any("session.lock" in n for n in names)
    (w / "region" / "r.0.0.mca").write_bytes(b"changed")
    for expect in ("World1 (restored)", "World1 (restored 2)"):
        plan = game.backups.prepare_restore(inst["id"], res["id"])
        assert plan["name"] == expect
        game.backups.run_restore(plan, FakeTask())
        restored = w.parent / expect
        assert (restored / "region" / "r.0.0.mca").read_bytes() == b"\x01" * 5000
    assert (w / "region" / "r.0.0.mca").read_bytes() == b"changed"   # the original is untouched


def test_backup_refused_while_the_game_runs(game, inst, monkeypatch):
    make_world(game, inst)
    monkeypatch.setattr(game.backups, "is_active", lambda i: True)
    with pytest.raises(ValidationError, match="Stop the game"):
        game.backups.create_world(inst["id"], "World1", FakeTask())
    monkeypatch.setattr(game.servers, "is_active", lambda i: True)
    with pytest.raises(ValidationError, match="Stop the game"):
        game.servers.add(inst["id"], "x", "example.com")


def test_cancelled_backup_leaves_nothing(game, inst, ctx):
    make_world(game, inst)
    with pytest.raises(TaskCancelled):
        game.backups.create_world(inst["id"], "World1", FakeTask(cancel_after=1))
    assert game.backups.list(inst["id"]) == []
    assert not list(ctx.paths.tmp_dir.glob("backup-*"))


def test_instance_backup_restores_as_a_new_instance(game, inst):
    g = game.instances.game_dir(inst["id"])
    (g / "mods").mkdir(parents=True)
    (g / "mods" / "a.jar").write_bytes(b"jar")
    (g / "logs").mkdir()
    (g / "logs" / "latest.log").write_text("noise")
    (g.parent / "content.json").write_text("{}")
    game.instances.update(inst["id"], {"jvm_args": "-Dfoo=1", "memory_mb": 3072})
    res = game.backups.create_instance(inst["id"], FakeTask())
    with zipfile.ZipFile(game.backups.folder(inst["id"]) / f"{res['id']}.zip") as z:
        names = set(z.namelist())
    assert "minecraft/mods/a.jar" in names and "content.json" in names and not any("logs" in n for n in names)
    plan = game.backups.prepare_restore(inst["id"], res["id"])
    game.backups.run_restore(plan, FakeTask())
    new = game.instances.get(plan["new_id"])
    assert new["name"] == "Test (restored)" and new["jvm_args"] == "-Dfoo=1" and new["memory_mb"] == 3072
    assert (game.instances.game_dir(new["id"]) / "mods" / "a.jar").read_bytes() == b"jar"
    assert (game.instances.game_dir(new["id"]).parent / "content.json").is_file()
    assert game.instances.get(inst["id"])["name"] == "Test"


def test_failed_instance_restore_removes_the_new_instance(game, inst):
    g = game.instances.game_dir(inst["id"])
    (g / "options.txt").write_text("x")
    res = game.backups.create_instance(inst["id"], FakeTask())
    plan = game.backups.prepare_restore(inst["id"], res["id"])
    with pytest.raises(TaskCancelled):
        game.backups.run_restore(plan, FakeTask(cancel_after=1))
    assert len(game.instances.list()[0]) == 1


def test_hostile_backup_zip_is_refused(game, inst):
    make_world(game, inst)
    res = game.backups.create_world(inst["id"], "World1", FakeTask())
    zip_path = game.backups.folder(inst["id"]) / f"{res['id']}.zip"
    with zipfile.ZipFile(zip_path, "w") as z:
        z.writestr("World1/level.dat", b"x")
        z.writestr("World1/../../evil.txt", b"x")
    plan = game.backups.prepare_restore(inst["id"], res["id"])
    with pytest.raises(ValidationError):
        game.backups.run_restore(plan, FakeTask())
    assert not (game.instances.game_dir(inst["id"]).parent.parent / "evil.txt").exists()
    with zipfile.ZipFile(zip_path, "w") as z:
        z.writestr("A/level.dat", b"x")
        z.writestr("B/level.dat", b"x")
    with pytest.raises(ValidationError, match="single world"):
        game.backups.run_restore(game.backups.prepare_restore(inst["id"], res["id"]), FakeTask())
    zip_path.write_bytes(b"not a zip")
    with pytest.raises(ValidationError, match="damaged"):
        game.backups.run_restore(game.backups.prepare_restore(inst["id"], res["id"]), FakeTask())


def test_backup_ids_are_checked_and_delete_works(game, inst):
    make_world(game, inst)
    res = game.backups.create_world(inst["id"], "World1", FakeTask())
    for bad in ("../x", "", None, "20240101-000000-zzzz/.."):
        with pytest.raises(ValidationError):
            game.backups.delete(inst["id"], bad)
    game.backups.delete(inst["id"], res["id"])
    assert game.backups.list(inst["id"]) == []


# --- screenshots ---
def test_screenshots_list_validate_and_delete(game, inst):
    s = game.instances.game_dir(inst["id"]) / "screenshots"
    s.mkdir(parents=True)
    (s / "a.png").write_bytes(png(1920, 1080))
    (s / "fake.jpg").write_bytes(b"jpg")
    (s / "notes.txt").write_text("no")
    (s / ".hidden.png").write_bytes(png())
    rows = game.screenshots.list(inst["id"])
    assert {r["name"] for r in rows} == {"a.png"}
    assert rows[0]["width"] == 1920
    for bad in ("../screenshots/a.png", "a/b.png", "notes.txt", ".hidden.png", "a.png", "0" * 24, 3):
        with pytest.raises(VortexError):
            game.screenshots.file(inst["id"], bad)
    game.screenshots.delete(inst["id"], rows[0]["id"])
    assert not (s / "a.png").exists()


def get(url):
    try:
        with urllib.request.urlopen(url, timeout=3) as r:
            return r.status, r.headers.get("Content-Type", ""), r.read()
    except urllib.error.HTTPError as e:
        return e.code, "", b""


def test_ui_server_serves_screenshots_only_with_the_token(game, inst):
    s = game.instances.game_dir(inst["id"]) / "screenshots"
    s.mkdir(parents=True)
    (s / "a.png").write_bytes(png())
    (game.instances.game_dir(inst["id"]) / "secret.png").write_bytes(png())
    server = UIServer(ui_dir(), shots=game.screenshots.served)
    base = server.start()
    try:
        iid = inst["id"]
        sid = game.screenshots.list(iid)[0]["id"]
        status, ctype, body = get(f"{base}/shots/{server.token}/{iid}/{sid}")
        assert status == 200 and ctype == "image/png" and body == png()
        for url in (f"{base}/shots/wrong/{iid}/{sid}", f"{base}/shots/{iid}/{sid}", f"{base}/shots/{server.token}/{iid}/a.png",
                    f"{base}/shots/{server.token}/{iid}/..%2fsecret.png", f"{base}/shots/{server.token}/{iid}/%2e%2e/secret.png",
                    f"{base}/shots/{server.token}/nope/{sid}", f"{base}/shots/"):
            assert get(url)[0] in (400, 403, 404), url
    finally:
        server.stop()


def test_api_screenshot_urls_carry_the_token(ctx, game, inst):
    api = Api(ctx)
    iid = api._game.instances.create("S", "1.21.4")["id"]
    shots = api._game.instances.game_dir(iid) / "screenshots"
    shots.mkdir(parents=True)
    (shots / "my shot.png").write_bytes(png())
    assert api.list_screenshots(iid)["data"][0]["url"] == ""
    api._shots_token = "tok"
    row = api.list_screenshots(iid)["data"][0]
    assert row["url"] == f"/shots/tok/{iid}/{row['id']}" and "my shot" not in row["url"]


# --- playtime ---
def test_record_play_counts_sessions(game, inst):
    game.instances.record_play(inst["id"], 600)
    game.instances.record_play(inst["id"], 1200)
    got = game.instances.get(inst["id"])
    assert got["playtime_s"] == 1800 and got["sessions"] == 2 and got["longest_session_s"] == 1200
