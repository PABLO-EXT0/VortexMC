"""P5 backend: panorama library, custom skin files, metadata stripping, the game's title panorama, stats, cursor position."""
import base64
import struct
import zipfile
import zlib

import pytest

from vortexmc.api import Api
from vortexmc.core.appearance_schema import PRESET_RULES, check_values
from vortexmc.core.config_migrate import CONFIG_VERSION, migrate
from vortexmc.core.errors import ValidationError
from vortexmc.core.imagecheck import strip_metadata
from vortexmc.services import appearance
from vortexmc.services import home_media as media
from vortexmc.services.cursor_pos import CursorPosition


def chunk(kind, data=b""):
    return struct.pack(">I", len(data)) + kind + data + struct.pack(">I", zlib.crc32(kind + data))


def png(width=64, height=64, extra=b""):
    head = struct.pack(">IIBBBBB", width, height, 8, 6, 0, 0, 0)
    pixels = zlib.compress(b"\x00" * ((width * 4 + 1) * height))
    return b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", head) + extra + chunk(b"IDAT", pixels) + chunk(b"IEND")


b64 = lambda data: base64.b64encode(data).decode("ascii")


def jpeg():
    sof = bytes.fromhex("ffc0 000b 08 0010 0010 01 01 11 00")
    return b"\xff\xd8" + b"\xff\xe1\x00\x06Exif" + b"\xff\xfe\x00\x04hi" + sof + b"\xff\xda\x00\x02pixels" + b"\xff\xd9"


def test_metadata_is_stripped_and_pixels_stay():
    dirty = png(extra=chunk(b"tEXt", b"Author\x00someone") + chunk(b"eXIf", b"gps"))
    clean = strip_metadata(dirty)
    assert b"tEXt" not in clean and b"eXIf" not in clean and clean == png()
    j = strip_metadata(jpeg())
    assert b"Exif" not in j and b"hi" not in j and j.endswith(b"pixels\xff\xd9")
    assert strip_metadata(b"not a picture") is None
    assert strip_metadata(png()[:-20]) is None


@pytest.mark.parametrize("kind,data,ok", [
    ("skin", png(64, 64), True), ("skin", png(64, 32), True), ("skin", png(32, 32), False), ("cape", png(64, 32), True), ("cape", png(64, 64), False),
    ("flat", png(300, 500), True), ("flat", png(3000, 10), False), ("skin", b"GIF89a" + b"\0" * 40, False), ("nope", png(), False),
])
def test_skin_files_are_checked_from_their_bytes(tmp_path, kind, data, ok):
    if ok:
        name = media.save_skin_file(tmp_path, kind, b64(data))
        assert (tmp_path / name).is_file() and name.endswith(".png") and len(name) == 20
    else:
        with pytest.raises(ValidationError):
            media.save_skin_file(tmp_path, kind, b64(data))


def test_skin_size_cap_and_damaged_base64(tmp_path):
    with pytest.raises(ValidationError):
        media.save_skin_file(tmp_path, "skin", "A" * (2 * 1024 ** 2))
    with pytest.raises(ValidationError):
        media.save_skin_file(tmp_path, "skin", "@@@not base64@@@")


def test_panorama_needs_the_right_shape(tmp_path):
    thumb = b64(png(64, 36))
    one = media.add_panorama(tmp_path, [], name="Valley", kind="image", files=[b64(png(100, 50))], thumb=thumb)
    assert one["kind"] == "image" and len(one["files"]) == 1
    assert len(media.add_panorama(tmp_path, [], name="Box", kind="cube", files=[b64(png(32, 32))] * 6, thumb=thumb)["files"]) == 6
    for bad in ({"kind": "cube", "files": [b64(png())]}, {"kind": "image", "files": []}, {"kind": "zip", "files": [b64(png())]}):
        with pytest.raises(ValidationError):
            media.add_panorama(tmp_path, [], name="x", thumb=thumb, **bad)
    with pytest.raises(ValidationError):
        media.add_panorama(tmp_path, [], name="<b>", kind="image", files=[b64(png())], thumb=thumb)
    with pytest.raises(ValidationError):
        media.add_panorama(tmp_path, [one] * 24, name="More", kind="image", files=[b64(png())], thumb=thumb)
    with pytest.raises(ValidationError):                                   # never a remote address, only bytes
        media.add_panorama(tmp_path, [], name="Far", kind="image", files=["https://example.test/a.png"], thumb=thumb)


def test_files_in_use_survive_tidying():
    ui = {"bg_image": "a.png", "skin_file": "b.png", "cape_file": "", "flat_file": "",
          "presets": [{"values": {"skin_file": "c.png"}}], "panoramas": [{"files": ["d.jpg"], "thumb": "e.jpg"}]}
    assert appearance.backgrounds_in_use(ui) == {"a.png", "b.png", "c.png", "d.jpg", "e.jpg"}


def test_bridge_adds_selects_and_removes(ctx):
    api = Api(ctx)
    got = api.add_panorama("Valley", "equirect", [b64(png(200, 100))], b64(png(64, 32)))
    ui = got["data"]["ui"]
    assert got["ok"] and ui["backdrop"] == "panorama" and ui["pano_id"] == ui["panoramas"][0]["id"]
    stored = ctx.paths.backgrounds_dir / ui["panoramas"][0]["files"][0]
    assert stored.is_file()
    assert api.set_custom_skin("skin", b64(png()))["ok"]
    gone = api.remove_panorama(ui["pano_id"])["data"]["ui"]
    assert gone["panoramas"] == [] and gone["backdrop"] == "auto" and gone["pano_id"] == "" and not stored.exists()
    assert (ctx.paths.backgrounds_dir / ctx.config.get()["ui"]["skin_file"]).is_file()
    assert api.clear_custom_skin("skin")["ok"] and ctx.config.get()["ui"]["skin_file"] == ""
    assert not api.set_custom_skin("skin", b64(b"plain text"))["ok"]


def test_game_panorama_is_read_from_the_jar_and_never_copied(ctx, tmp_path):
    api = Api(ctx)
    folder = api._game.mojang.versions_dir / "1.21.11"
    folder.mkdir(parents=True)
    with zipfile.ZipFile(folder / "1.21.11.jar", "w") as z:
        for name in media.GAME_FACES:
            z.writestr(name, png(32, 32))
    before = {p for p in ctx.paths.root.rglob("*") if p.is_file()}
    assert api.list_game_panoramas()["data"] == ["1.21.11"]
    assert len(api.read_game_panorama("1.21.11")["data"]) == 6
    assert {p for p in ctx.paths.root.rglob("*") if p.is_file()} == before
    assert not api.read_game_panorama("../../etc")["ok"]
    (folder / "1.21.11.jar").write_bytes(b"not a zip")
    assert api.read_game_panorama("1.21.11")["data"] is None


def test_stats_add_up_and_survive_a_bad_instance():
    def mods(i):
        if i["id"] == "b":
            raise OSError
        return 3
    assert media.home_stats([{"id": "a", "playtime_s": 100, "sessions": 2}, {"id": "b", "playtime_s": None}], mods) == {"playtime_s": 100, "instances": 2, "launches": 2, "mods": 3}


def test_cursor_reports_per_system():
    assert CursorPosition("win32", windows=lambda: lambda: (5, 6)).read() == {"x": 5, "y": 6}
    assert CursorPosition("linux", x11=lambda: None).support() == {"supported": False}
    assert CursorPosition("darwin").support() == {"supported": False}


def test_settings_rules_refuse_urls_and_css():
    for bad in ({"skin_file": "https://x.test/a.png"}, {"pano_game": "../up"}, {"skin_source": "web"}, {"pano_blur": 99}):
        with pytest.raises(ValueError):
            check_values(bad, PRESET_RULES)


def test_community_link_is_https_only(ctx):
    for bad in ("http://x.test", "javascript:alert(1)", "https://x.test/<b>"):
        assert ctx.config.update({"ui": {"community_url": "https://ok.test/a"}})
        with pytest.raises(Exception):  # noqa: B017
            ctx.config.update({"ui": {"community_url": bad}})


def test_migration_keeps_the_players_look():
    raw = {"version": 4, "ui": {"theme": "light", "accent": "#123456", "backdrop": "image", "bg_image": "a.png"}}
    out = migrate(raw)
    assert out["version"] == CONFIG_VERSION == 6 and out["ui"] == raw["ui"]
