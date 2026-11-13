"""A mod's own picture, read from its jar and served only under the window's token."""
import json
import urllib.error
import urllib.request
import zipfile

from vortexmc.core.paths import ui_dir
from vortexmc.core.uiserver import UIServer
from vortexmc.services.mod_icons import ModIcons, jar_icon

PNG = bytes.fromhex("89504e470d0a1a0a0000000d49484452000000010000000108060000001f15c4890000000d49444154789c6360000002000001e221bc330000000049454e44ae426082")


def jar(path, members):
    with zipfile.ZipFile(path, "w") as z:
        for name, data in members.items():
            z.writestr(name, data)
    return path


def test_fabric_icon_by_name_and_by_size(tmp_path):
    one = jar(tmp_path / "a.jar", {"fabric.mod.json": json.dumps({"id": "a", "icon": "assets/a/icon.png"}), "assets/a/icon.png": PNG})
    assert jar_icon(one)[:2] == (PNG, "image/png")
    sized = jar(tmp_path / "b.jar", {"fabric.mod.json": json.dumps({"id": "b", "icon": {"16": "s.png", "128": "m.png", "512": "big.png"}}), "m.png": PNG, "s.png": b"x", "big.png": b"y"})
    assert jar_icon(sized)[0] == PNG      # the largest up to 256 px


def test_forge_quilt_legacy_and_pack_png(tmp_path):
    forge = jar(tmp_path / "f.jar", {"META-INF/mods.toml": 'modLoader="javafml"\n[[mods]]\nmodId="f"\nlogoFile="logo.png"\n', "logo.png": PNG})
    quilt = jar(tmp_path / "q.jar", {"quilt.mod.json": json.dumps({"quilt_loader": {"id": "q", "metadata": {"icon": "q.png"}}}), "q.png": PNG})
    old = jar(tmp_path / "o.jar", {"mcmod.info": json.dumps([{"modid": "o", "logoFile": "o.png"}]), "o.png": PNG})
    plain = jar(tmp_path / "p.jar", {"pack.png": PNG})
    for j in (forge, quilt, old, plain):
        assert jar_icon(j)[0] == PNG, j.name


def test_nothing_unsafe_or_wrong_is_served(tmp_path):
    for members in ({"fabric.mod.json": json.dumps({"id": "a", "icon": "../../etc/passwd.png"})},
                    {"fabric.mod.json": json.dumps({"id": "a", "icon": "/abs.png"}), "abs.png": PNG},
                    {"fabric.mod.json": json.dumps({"id": "a", "icon": "i.png"}), "i.png": b"<svg onload=alert(1)>"},      # not a picture, whatever its name
                    {"fabric.mod.json": json.dumps({"id": "a", "icon": "i.png"}), "i.png": PNG + b"0" * (1024 ** 2)},      # over 1 MiB
                    {"fabric.mod.json": json.dumps({"id": "a"})}):
        assert jar_icon(jar(tmp_path / "x.jar", members)) is None, members
    (tmp_path / "bad.jar").write_bytes(b"not a zip")
    assert jar_icon(tmp_path / "bad.jar") is None


def test_served_checks_the_file_name_keeps_the_picture_and_remembers_none(tmp_path):
    game = tmp_path / "game"
    (game / "mods").mkdir(parents=True)
    jar(game / "mods" / "a.jar", {"fabric.mod.json": json.dumps({"id": "a", "icon": "i.png"}), "i.png": PNG})
    jar(game / "mods" / "empty.jar.disabled", {"fabric.mod.json": json.dumps({"id": "e"})})
    icons = ModIcons(tmp_path / "cache", lambda iid: game)
    path, mime = icons.served("x", "a.jar")
    assert mime == "image/png" and path.read_bytes() == PNG and icons.served("x", "a.jar")[0] == path
    assert icons.served("x", "empty.jar.disabled") is None and icons.served("x", "empty.jar.disabled") is None      # the second answer is the kept "none"
    for name in ("../a.jar", "a.txt", "sub/a.jar", "", "missing.jar"):
        assert icons.served("x", name) is None, name


def test_the_ui_server_serves_it_only_under_its_token(tmp_path):
    game = tmp_path / "game"
    (game / "mods").mkdir(parents=True)
    jar(game / "mods" / "a.jar", {"pack.png": PNG})
    icons = ModIcons(tmp_path / "cache", lambda iid: game)
    server = UIServer(ui_dir(), modicons=icons.served)
    base = server.start()
    try:
        with urllib.request.urlopen(f"{base}/modicon/{server.token}/inst/a.jar") as r:
            assert r.status == 200 and r.read() == PNG
        for bad in (f"{base}/modicon/wrong/inst/a.jar", f"{base}/modicon/{server.token}/inst/nope.jar", f"{base}/modicon/{server.token}/a.jar"):
            try:
                urllib.request.urlopen(bad)
                raise AssertionError(bad)
            except urllib.error.HTTPError as e:
                assert e.code == 404
    finally:
        server.stop()
