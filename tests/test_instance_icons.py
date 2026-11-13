"""Instance icons: a built-in key or one uploaded picture stored in the instance's folder; shown by every layout.
Rename is the existing update_instance(name): the display name only, never the folder."""
import base64
import struct
import zlib

import pytest

from vortexmc.api import Api
from vortexmc.core.errors import ValidationError
from vortexmc.services import instance_icons
from vortexmc.services.instances import Instances


def png(width=16, height=16):
    def chunk(kind, body):
        return struct.pack(">I", len(body)) + kind + body + struct.pack(">I", zlib.crc32(kind + body))
    rows = b"".join(b"\x00" + b"\x10\x80\xd0\xff" * width for _ in range(height))
    return b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", width, height, 8, 6, 0, 0, 0)) + chunk(b"IDAT", zlib.compress(rows)) + chunk(b"IEND", b"")


def b64(data):
    return base64.b64encode(data).decode()


def test_keys_are_checked_and_the_two_sets_do_not_overlap():
    assert instance_icons.check_key("") == "" and instance_icons.check_key(None) == ""
    for key in ("star", "workbench", "custom"):
        assert instance_icons.check_key(key) == key
    for bad in ("../x", "custom:Pic", "STAR", 1, "star ", "evil"):
        with pytest.raises(ValidationError):
            instance_icons.check_key(bad)
    assert not set(instance_icons.GLYPHS) & set(instance_icons.BLOCKS) and len(set(instance_icons.BUILTIN)) == len(instance_icons.BUILTIN)


@pytest.mark.parametrize("make", [lambda: "!!notbase64", lambda: b64(b"GIF89a" + b"x" * 40), lambda: b64(png(512, 512)), lambda: "", lambda: b64(png()) * 5000, lambda: 7])
def test_a_bad_picture_is_refused_and_nothing_is_written(tmp_path, make):
    with pytest.raises(ValidationError):
        instance_icons.save(tmp_path, make())
    assert not list(tmp_path.iterdir())


def test_a_picture_is_stored_under_a_fixed_name_and_read_back(tmp_path):
    instance_icons.save(tmp_path, b64(png()))
    assert [p.name for p in tmp_path.iterdir()] == ["icon.png"]
    assert instance_icons.data_url(tmp_path).startswith("data:image/png;base64,")
    instance_icons.remove(tmp_path)
    assert instance_icons.data_url(tmp_path) == "" and not list(tmp_path.iterdir())


def test_the_instance_keeps_its_icon_and_custom_needs_a_picture(tmp_path):
    s = Instances(tmp_path)
    i = s.create("Alpha", "1.20.1")
    assert i.get("icon") in (None, "")
    assert s.update(i["id"], {"icon": "flame"})["icon"] == "flame" and s.get(i["id"])["icon"] == "flame"
    with pytest.raises(ValidationError):
        s.update(i["id"], {"icon": "custom"})      # nothing uploaded yet
    assert s.set_icon_picture(i["id"], b64(png()))["icon"] == "custom" and s.icon_picture(i["id"]).startswith("data:image/png")
    assert s.update(i["id"], {"icon": "star"})["icon"] == "star" and s.icon_picture(i["id"])      # the picture stays for a later 'custom'
    s.delete(i["id"])
    assert not (tmp_path / i["id"]).exists()


def test_rename_changes_the_display_name_only(tmp_path):
    s = Instances(tmp_path)
    i = s.create("Alpha", "1.20.1")
    got = s.update(i["id"], {"name": "Beta"})
    assert got["name"] == "Beta" and got["id"] == i["id"] and (tmp_path / i["id"]).is_dir() and s.game_dir(i["id"]).is_dir()
    for bad in ("", "  ", "x" * 65):
        with pytest.raises(ValidationError):
            s.update(i["id"], {"name": bad})


def test_the_bridge_sets_icons_and_lists_the_picture(ctx):
    api = Api(ctx)
    made = api._game.instances.create("Gamma", "1.20.1")
    iid = made["id"]
    assert api.set_instance_icon(iid, "heart")["data"]["icon"] == "heart"
    assert api.set_instance_icon(iid, "nope")["ok"] is False and api.set_instance_icon(iid, "custom")["ok"] is False
    done = api.upload_instance_icon(iid, b64(png()))["data"]
    assert done["icon"] == "custom" and done["icon_data"].startswith("data:image/png;base64,")
    listed = api.list_instances()["data"]["instances"]
    assert [i["icon_data"][:15] for i in listed if i["id"] == iid] == ["data:image/png;"]
    assert api.upload_instance_icon(iid, "AAAA")["ok"] is False and api.upload_instance_icon("../x", b64(png()))["ok"] is False
    assert "icon_data" not in api.set_instance_icon(iid, "")["data"] and api.get_instance(iid)["data"]["icon"] == ""
    assert api.update_instance(iid, {"name": "Delta"})["data"]["name"] == "Delta"      # Rename: the existing method
