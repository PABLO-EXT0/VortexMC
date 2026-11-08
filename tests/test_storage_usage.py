"""Settings > Storage > Disk usage: sizes add up, biggest worlds come first, links are never followed, names stay text."""
import os

import pytest

from vortexmc.api import Api
from vortexmc.services import storage_usage as su
from worldfx import game, inst, make_world  # noqa: F401  (fixtures)


def test_measure_counts_files_and_skips_links(tmp_path):
    (tmp_path / "a").mkdir()
    (tmp_path / "a" / "f").write_bytes(b"x" * 1000)
    (tmp_path / "g").write_bytes(b"y" * 500)
    outside = tmp_path.parent / "outside-big"
    outside.mkdir(exist_ok=True)
    (outside / "huge").write_bytes(b"z" * 100_000)
    try:
        os.symlink(outside, tmp_path / "link")
    except OSError:
        pytest.skip("no symlinks here")
    assert su.measure(tmp_path) == (1500, True)


def test_measure_reports_at_least_past_the_file_limit(tmp_path):
    for i in range(5):
        (tmp_path / f"f{i}").write_bytes(b"x" * 10)
    size, complete = su.measure(tmp_path, limit=3)
    assert complete is False and size <= 30


def test_measure_skip_leaves_a_folder_out(tmp_path):
    (tmp_path / "keep").mkdir()
    (tmp_path / "keep" / "f").write_bytes(b"x" * 100)
    (tmp_path / "skip").mkdir()
    (tmp_path / "skip" / "f").write_bytes(b"x" * 900)
    assert su.measure(tmp_path, skip=frozenset({str(tmp_path / "skip")})) == (100, True)


def test_report_lists_worlds_biggest_first_and_adds_up(game, inst):
    small = make_world(game, inst, "Small", title="Small One")
    big = make_world(game, inst, "Big", title="Big One")
    (big / "region" / "r.1.1.mca").write_bytes(b"\x02" * 90_000)
    (game.instances.game_dir(inst["id"]) / "mods").mkdir()
    (game.instances.game_dir(inst["id"]) / "mods" / "m.jar").write_bytes(b"j" * 2000)
    r = game.storage_usage.report()
    assert [w["title"] for w in r["worlds"]] == ["Big One", "Small One"]
    assert r["worlds"][0]["instance_name"] == "Test" and r["worlds"][0]["instance_id"] == inst["id"]
    cats = {c["key"]: c["size"] for c in r["categories"]}
    assert cats["worlds"] == sum(w["size"] for w in r["worlds"]) > 90_000
    assert cats["instances"] >= 2000                       # the mod, and instance.json, are not counted as worlds
    row = r["instances"][0]
    assert row["world_count"] == 2 and row["worlds_size"] == cats["worlds"] and row["size"] >= row["worlds_size"] + 2000
    assert r["total"] == sum(c["size"] for c in r["categories"])
    assert r["free"] is None or r["free"] >= 0
    assert small.is_dir() and big.is_dir()                  # read-only: nothing was touched


def test_trash_is_split_from_world_trash(game, inst, ctx):
    (ctx.paths.trash_dir / "abc").mkdir(parents=True)
    (ctx.paths.trash_dir / "abc" / "f").write_bytes(b"t" * 300)
    (ctx.paths.trash_dir / "worlds" / "w1").mkdir(parents=True)
    (ctx.paths.trash_dir / "worlds" / "w1" / "f").write_bytes(b"w" * 700)
    cats = {c["key"]: c["size"] for c in game.storage_usage.report()["categories"]}
    assert cats["trash"] == 300 and cats["world_trash"] == 700


def test_names_are_cleaned_and_capped(game, inst):
    make_world(game, inst, "Ctl", title="Bad\x07Name" + "x" * 200)
    title = game.storage_usage.report()["worlds"][0]["title"]
    assert "\x07" not in title and len(title) <= su.NAME_LIMIT


def test_a_linked_world_folder_is_not_followed(game, inst, tmp_path):
    saves = game.instances.game_dir(inst["id"]) / "saves"
    saves.mkdir(parents=True)
    target = tmp_path / "elsewhere"
    target.mkdir()
    (target / "level.dat").write_bytes(b"x")
    (target / "big").write_bytes(b"b" * 50_000)
    try:
        os.symlink(target, saves / "Linked")
    except OSError:
        pytest.skip("no symlinks here")
    r = game.storage_usage.report()
    assert r["worlds"] == [] and r["categories"][0]["size"] == 0


def test_only_the_top_worlds_are_returned(game, inst, monkeypatch):
    monkeypatch.setattr(su, "TOP_WORLDS", 2)
    for i in range(4):
        make_world(game, inst, f"W{i}")
    r = game.storage_usage.report()
    assert len(r["worlds"]) == 2 and r["more_worlds"] == 2 and r["world_count"] == 4


def test_bridge_method_returns_the_report(ctx):
    res = Api(ctx).get_storage_usage()
    assert res["ok"] is True and {"total", "categories", "instances", "worlds"} <= set(res["data"])
