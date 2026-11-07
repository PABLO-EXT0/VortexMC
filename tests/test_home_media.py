"""P5 backend: custom skin files, metadata stripping, stats, cursor position. (The panorama library is gone.)"""
import base64
import struct
import zlib

import pytest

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




def test_files_in_use_survive_tidying():
    ui = {"bg_image": "a.png", "skin_file": "b.png", "cape_file": "", "flat_file": "",
          "presets": [{"values": {"skin_file": "c.png"}}]}
    assert appearance.backgrounds_in_use(ui) == {"a.png", "b.png", "c.png"}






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
    for bad in ({"skin_file": "https://x.test/a.png"}, {"skin_source": "web"}, {"bg_blur": 99}, {"bg_image": "../up.png"}):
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
    # The picture stays; the old Home picture choice (backdrop) is retired: there is one static backdrop now.
    assert out["version"] == CONFIG_VERSION == 7 and out["ui"] == {"theme": "light", "accent": "#123456", "bg_image": "a.png"}
