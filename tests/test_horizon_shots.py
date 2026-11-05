"""M19a: Horizon screenshots. Ids not paths, hostile files, caps, live changes, delete + undo, latest, thumbnails, zip export."""
import base64
import os
import struct
import zipfile

import pytest

from vortexmc.api import Api
from vortexmc.core.errors import VortexError
from vortexmc.core.imagecheck import MAX_BYTES, MAX_SIDE, image_facts, parse_head
from vortexmc.services.screenshots import shot_id
from worldfx import png


@pytest.fixture
def box(ctx):
    api = Api(ctx)
    iid = api._game.instances.create("H", "26.3", kind="horizon")["id"]
    folder = api._game.instances.game_dir(iid) / "screenshots"
    folder.mkdir(parents=True)
    return api, iid, folder, api._game.screenshots


def jpeg(w=16, h=9):
    return b"\xff\xd8\xff\xe0\x00\x04\x00\x00\xff\xc0\x00\x0b\x08" + struct.pack(">HH", h, w) + b"\x01\x01\x11\x00" + b"\0" * 8 + b"\xff\xd9"


def test_horizon_lists_its_own_folder(box):
    api, iid, folder, _ = box
    (folder / "2026-11-05_20.00.00.png").write_bytes(png(1920, 1080))
    rows = api.list_screenshots(iid)["data"]
    assert [r["name"] for r in rows] == ["2026-11-05_20.00.00.png"] and rows[0]["width"] == 1920


def test_bridge_takes_ids_never_paths(box):
    api, iid, folder, shots = box
    (folder / "a.png").write_bytes(png())
    (folder.parent / "secret.png").write_bytes(png())
    for bad in ("a.png", "../secret.png", "/etc/passwd", "z" * 24, "0" * 24, "", None, 5, ["a.png"]):
        assert not api.delete_screenshot(iid, bad)["ok"]
        assert shots.served(iid, str(bad)) is None
    assert (folder / "a.png").is_file()
    assert shots.file(iid, shot_id("a.png")) == folder / "a.png"


@pytest.mark.parametrize("name,body", [
    ("html.png", b"<script>alert(1)</script>" + b"x" * 40), ("empty.png", b""), ("svg.jpg", b"<svg onload=alert(1)>"),
    ("jpeg-as.png", jpeg()), ("png-as.jpg", png()),
    ("huge.png", b"\x89PNG\r\n\x1a\n" + struct.pack(">I", 13) + b"IHDR" + struct.pack(">II", MAX_SIDE + 1, 4) + b"\x08\x06\0\0\0" + b"\0" * 20),
    ("bomb.png", b"\x89PNG\r\n\x1a\n" + struct.pack(">I", 13) + b"IHDR" + struct.pack(">II", 16000, 16000) + b"\x08\x06\0\0\0" + b"\0" * 20),
    ("zero.png", b"\x89PNG\r\n\x1a\n" + struct.pack(">I", 13) + b"IHDR" + struct.pack(">II", 0, 0) + b"\x08\x06\0\0\0"),
    ("badjpeg.jpg", b"\xff\xd8\xff\xe0\x00\x01"),
])
def test_hostile_files_are_not_listed_or_served(box, name, body):
    api, iid, folder, shots = box
    (folder / name).write_bytes(body)
    assert api.list_screenshots(iid)["data"] == []
    assert shots.served(iid, shot_id(name)) is None


def test_size_cap_and_links(box, tmp_path):
    api, iid, folder, _ = box
    big = folder / "big.png"
    with open(big, "wb") as f:
        f.write(png())
        f.truncate(MAX_BYTES + 1)
    assert image_facts(big) is None
    out = tmp_path / "outside.png"
    out.write_bytes(png())
    os.symlink(out, folder / "link.png")
    (folder / "debug").mkdir()
    (folder / "debug" / "atlas.png").write_bytes(png())
    assert api.list_screenshots(iid)["data"] == []


def test_a_picture_being_written_waits_then_appears(box):
    api, iid, folder, shots = box
    now = [1000.0]
    shots._clock = lambda: now[0]
    path = folder / "new.png"
    path.write_bytes(png()[:-12])
    os.utime(path, (999.0, 999.0))
    assert shots.list(iid) == []
    now[0] = 2000.0
    assert len(shots.list(iid)) == 1       # never finished: shown anyway after a while, the browser copes


def test_live_add_changes_the_signature(box):
    api, iid, folder, _ = box
    first = api.screenshots_signature(iid)["data"]
    assert api.screenshots_signature(iid)["data"] == first
    (folder / "b.png").write_bytes(png())
    second = api.screenshots_signature(iid)["data"]
    assert second != first and len(api.list_screenshots(iid)["data"]) == 1


def test_delete_goes_to_trash_with_its_hdr_copy_and_undo_brings_both(box):
    api, iid, folder, _ = box
    (folder / "a.png").write_bytes(png())
    (folder / "a-hdr.png").write_bytes(png())
    rows = api.list_screenshots(iid)["data"]
    assert len(rows) == 1 and rows[0]["hdr"] is True
    ids = api.delete_screenshot(iid, rows[0]["id"])["data"]
    assert len(ids) == 2 and not list(folder.iterdir())
    for i in ids:
        assert api.restore_trash(i)["ok"]
    assert {p.name for p in folder.iterdir()} == {"a.png", "a-hdr.png"}


def test_an_orphan_hdr_copy_is_listed(box):
    api, iid, folder, _ = box
    (folder / "a-hdr.png").write_bytes(png())
    assert [r["name"] for r in api.list_screenshots(iid)["data"]] == ["a-hdr.png"]


def test_bulk_delete_is_all_or_nothing_on_a_bad_id(box):
    api, iid, folder, _ = box
    (folder / "a.png").write_bytes(png())
    good = api.list_screenshots(iid)["data"][0]["id"]
    assert not api.delete_screenshots(iid, [good, "f" * 24])["ok"]
    assert (folder / "a.png").is_file()
    assert not api.delete_screenshots(iid, [])["ok"] and not api.delete_screenshots(iid, "x")["ok"]
    assert api.delete_screenshots(iid, [good])["ok"] and not (folder / "a.png").exists()


def test_latest_and_wallpaper(box):
    api, iid, folder, _ = box
    assert api.latest_screenshot(iid)["data"] is None
    (folder / "old.png").write_bytes(png())
    os.utime(folder / "old.png", (100, 100))
    (folder / "new.png").write_bytes(png())
    latest = api.latest_screenshot(iid)["data"]
    assert latest["name"] == "new.png"
    old = shot_id("old.png")
    assert api.get_screenshot_wallpaper(iid)["data"] is None
    assert api.set_screenshot_wallpaper(iid, old)["ok"] and api.get_screenshot_wallpaper(iid)["data"]["name"] == "old.png"
    (folder / "old.png").unlink()
    assert api.get_screenshot_wallpaper(iid)["data"] is None     # gone: Home falls back
    assert not api.set_screenshot_wallpaper(iid, "nope")["ok"]
    assert api.set_screenshot_wallpaper(iid, "")["ok"]


def test_thumbnails_are_checked_and_cached_in_the_data_folder(box, ctx):
    api, iid, folder, shots = box
    (folder / "a.png").write_bytes(png())
    sid = shot_id("a.png")
    for bad in ("not base64!", base64.b64encode(png()).decode(), base64.b64encode(jpeg(4000, 4000)).decode(), base64.b64encode(b"x" * 400000).decode(), 5):
        assert not api.put_screenshot_thumb(iid, sid, bad)["ok"]
    assert api.put_screenshot_thumb(iid, sid, base64.b64encode(jpeg(480, 270)).decode())["ok"]
    assert api.list_screenshots(iid)["data"][0]["thumb"] is True
    found = shots.served(iid, f"{sid}.thumb")
    assert found.is_file() and ctx.paths.cache_dir in found.parents
    assert not api.put_screenshot_thumb(iid, "../x", base64.b64encode(jpeg()).decode())["ok"]
    (folder / "a.png").write_bytes(png(32, 32))      # the file changed: the old thumbnail no longer counts
    assert api.list_screenshots(iid)["data"][0]["thumb"] is False


def test_export_zip_cleans_names(box, tmp_path):
    api, iid, folder, shots = box
    (folder / "ok name.png").write_bytes(png())
    (folder / "ev il%$&.png").write_bytes(png())
    out = tmp_path / "shots.zip"
    assert shots.export_zip(iid, [r["id"] for r in shots.list(iid)], out) == 2
    with zipfile.ZipFile(out) as zf:
        names = zf.namelist()
    assert all("/" not in n and "\\" not in n and not n.startswith(".") for n in names) and len(set(names)) == 2
    with pytest.raises(VortexError):
        shots.export_zip(iid, ["f" * 24], tmp_path / "x.zip")
    assert not (tmp_path / "x.zip").exists()


def test_save_needs_a_window(box):
    api, iid, folder, _ = box
    (folder / "a.png").write_bytes(png())
    sid = shot_id("a.png")
    assert not api.save_screenshot_as(iid, sid)["ok"] and not api.export_screenshots(iid, [sid])["ok"]


def test_head_parser_reads_real_shapes():
    assert parse_head(png(7, 5)) == ("png", 7, 5)
    assert parse_head(jpeg(7, 5)) == ("jpeg", 7, 5)
    assert parse_head(b"GIF89a" + b"\0" * 30) is None
