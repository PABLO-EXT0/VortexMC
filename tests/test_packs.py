"""The Packs page: options.txt, pack formats, malicious zips, order, active shader, presets, updates with rollback."""
import base64
import json
import zipfile

import pytest

from packsfx import PNG, drop, pack_zip, pk, publish_pack, shader_zip, task, world  # noqa: F401  (fixtures)
from vortexmc.core.errors import NotFoundError, ValidationError, VortexError
from vortexmc.core.textconfig import backup, get_option, get_prop, parse_list, render_list, set_option, set_prop
from vortexmc.services.pack_formats import PackFormats, fit, format_in_jar, format_of_version, uses_file_prefix
from vortexmc.services.pack_meta import check_pack_zip, clean_text, read_mcmeta

OPTIONS = ('version:4325\n# a comment someone wrote\nfov:0.5\r\nunknownModKey:{"a":1}\nresourcePacks:["vanilla","file/A.zip"]\n'
           'incompatibleResourcePacks:[]\nlang:en_us')


# --- options.txt ---
def test_round_trip_keeps_every_other_line_and_ending():
    text = set_option(OPTIONS, "resourcePacks", render_list(["vanilla", "file/B.zip", "file/A.zip"]))
    assert text == OPTIONS.replace('["vanilla","file/A.zip"]', '["vanilla","file/B.zip","file/A.zip"]')
    assert set_option(text, "resourcePacks", '["vanilla","file/A.zip"]') == OPTIONS


def test_a_new_key_goes_at_the_end_and_bad_bytes_survive(pk):
    assert set_option("a:1", "b", "2") == "a:1\nb:2\n"
    assert set_option("", "b", "2") == "b:2\n"
    raw = b'lang:en_us\nname:caf\xe9\nresourcePacks:["vanilla"]\n'
    (pk.game / "options.txt").write_bytes(raw)
    pk.put("resourcepacks", "A.zip", pack_zip())
    pk.packs.set_enabled(pk.iid, "resourcepacks/A.zip", True)
    assert (pk.game / "options.txt").read_bytes() == raw.replace(b'["vanilla"]', b'["vanilla","file/A.zip"]')


def test_line_breaks_cannot_get_in():
    with pytest.raises(ValidationError):
        set_option("", "resourcePacks", '["a"]\nfov:9')


def test_pack_names_with_quotes_stay_one_json_value():
    names = ['file/He said "hi".zip', "file/ünï.zip"]
    text = set_option("", "resourcePacks", render_list(names))
    assert text.count("\n") == 1 and parse_list(get_option(text, "resourcePacks")) == names


def test_unreadable_list_is_left_alone(pk):
    (pk.game / "options.txt").write_text("resourcePacks:not json\n", encoding="utf-8")
    pk.put("resourcepacks", "A.zip", pack_zip())
    with pytest.raises(ValidationError):
        pk.packs.set_enabled(pk.iid, "resourcepacks/A.zip", True)
    assert pk.options() == "resourcePacks:not json\n"


def test_backup_is_timestamped_and_capped(tmp_path):
    f = tmp_path / "options.txt"
    f.write_text("a:1", encoding="utf-8")
    for _ in range(14):
        made = backup(f, tmp_path / "b", keep=5)
    assert made.name.startswith("options.txt.") and made.read_text(encoding="utf-8") == "a:1"
    assert len(list((tmp_path / "b").glob("*.bak"))) == 5


def test_properties_as_java_writes_them():
    text = "#Iris\n#Mon\nallowUnknownShaders=false\nshaderPack=Old\\: pack.zip\nenableShaders=true\n"
    assert get_prop(text, "shaderPack") == "Old: pack.zip"
    new = set_prop(text, "shaderPack", "Bä r=1.zip")
    assert "shaderPack=B\\u00E4 r\\=1.zip\n" in new and "#Iris\n#Mon\nallowUnknownShaders=false\n" in new
    assert get_prop(new, "shaderPack") == "Bä r=1.zip"
    assert get_prop("key : value", "key") == "value"
    assert get_prop("a=1\n#b=2", "b") is None


# --- turning on, order ---
def test_enable_creates_a_list_from_the_default(pk):
    pk.put("resourcepacks", "A.zip", pack_zip())
    pk.packs.set_enabled(pk.iid, "resourcepacks/A.zip", True)
    assert get_option(pk.options(), "resourcePacks") == '["vanilla","file/A.zip"]'
    pk.packs.set_enabled(pk.iid, "resourcepacks/A.zip", False)
    assert get_option(pk.options(), "resourcePacks") == '["vanilla"]'
    assert len(list((pk.game / ".vortex/backups").glob("options.txt.*.bak"))) == 1



def test_reorder_is_top_first_and_keeps_built_ins_and_stale_entries(pk):
    for n in "ABC":
        pk.put("resourcepacks", f"{n}.zip", pack_zip())
    (pk.game / "options.txt").write_text('resourcePacks:["vanilla","fabric","file/gone.zip","file/A.zip","file/B.zip","file/C.zip"]\n', encoding="utf-8")
    view = pk.packs.view(pk.iid)
    assert [r["file"] for r in view["resource"]] == ["C.zip", "B.zip", "A.zip"]
    pk.packs.reorder(pk.iid, ["resourcepacks/A.zip", "resourcepacks/C.zip", "resourcepacks/B.zip"])
    assert parse_list(get_option(pk.options(), "resourcePacks")) == ["vanilla", "fabric", "file/gone.zip", "file/B.zip", "file/C.zip", "file/A.zip"]


def test_reorder_refuses_a_stale_or_made_up_list(pk):
    pk.put("resourcepacks", "A.zip", pack_zip())
    pk.packs.set_enabled(pk.iid, "resourcepacks/A.zip", True)
    for bad in (["resourcepacks/A.zip", "resourcepacks/B.zip"], [], ["../options.txt"]):
        with pytest.raises(ValidationError):
            pk.packs.reorder(pk.iid, bad)


def test_nothing_changes_while_the_game_runs(pk):
    pk.put("resourcepacks", "A.zip", pack_zip())
    pk.w.active.add(pk.iid)
    with pytest.raises(ValidationError):
        pk.packs.set_enabled(pk.iid, "resourcepacks/A.zip", True)
    with pytest.raises(ValidationError):
        pk.packs.remove(pk.iid, "resourcepacks/A.zip")


@pytest.mark.parametrize("bad", ["resourcepacks/../options.txt", "../x.zip", "resourcepacks/", "shaderpacks/a.zip", "resourcepacks/.hidden.zip", 5])
def test_ids_only_reach_what_a_listing_finds(pk, bad):
    pk.put("resourcepacks", ".hidden.zip", pack_zip())
    with pytest.raises(VortexError):
        pk.packs.set_enabled(pk.iid, bad, True)


# --- pack format ---
def test_format_table_and_jar():
    assert format_of_version("1.20.1") == (15, 0) and format_of_version("1.21.11") == (75, 0) and format_of_version("26.3") == (97, 1)
    assert format_of_version("25w01a") is None


@pytest.mark.parametrize("value,want", [(34, (34, 0)), ({"resource": 15, "data": 15}, (15, 0)), ({"resource_major": 69, "resource_minor": 2}, (69, 2))])
def test_the_jars_own_number_wins(tmp_path, value, want):
    jar = tmp_path / "1.21.1.jar"
    with zipfile.ZipFile(jar, "w") as z:
        z.writestr("version.json", json.dumps({"pack_version": value}))
    assert format_in_jar(jar) == want
    assert PackFormats(lambda _mc: jar).of("1.21.1") == want


def declared(pack):
    return read_mcmeta(json.dumps({"pack": pack}).encode())[1]


@pytest.mark.parametrize("pack,current,want", [
    ({"pack_format": 34}, (34, 0), "ok"),
    ({"pack_format": 15}, (34, 0), "old"),
    ({"pack_format": 46}, (34, 0), "new"),
    ({"pack_format": 15, "supported_formats": [15, 34]}, (34, 0), "ok"),
    ({"pack_format": 15, "supported_formats": {"min_inclusive": 15, "max_inclusive": 22}}, (34, 0), "old"),
    ({"pack_format": 15, "supported_formats": [15, 34]}, (15, 0), "ok"),
    ({"pack_format": 8, "supported_formats": [8, 15]}, (9, 0), "old"),      # before 1.20.2 the game reads only pack_format
    ({"min_format": 69, "max_format": 97}, (97, 1), "ok"),
    ({"min_format": [69, 0], "max_format": [75, 0]}, (75, 1), "old"),
    ({"min_format": [97, 2], "max_format": 99}, (97, 1), "new"),
])
def test_pack_format_warning(pack, current, want):
    assert fit(declared(pack), current) == want


def test_unknown_game_version_is_silent():
    assert fit(declared({"pack_format": 1}), None) == "unknown"


def test_row_warns_and_turning_it_on_tells_the_game_it_was_meant(pk):
    pk.put("resourcepacks", "Old.zip", pack_zip({"pack": {"pack_format": 3, "description": "x"}}))
    pk.put("resourcepacks", "New.zip", pack_zip())
    assert pk.row("resourcepacks/Old.zip")["compat"] == "old" and pk.row("resourcepacks/New.zip")["compat"] == "ok"
    pk.packs.set_enabled(pk.iid, "resourcepacks/Old.zip", True)
    assert get_option(pk.options(), "incompatibleResourcePacks") == '["file/Old.zip"]'
    pk.packs.set_enabled(pk.iid, "resourcepacks/Old.zip", False)
    assert get_option(pk.options(), "incompatibleResourcePacks") == "[]"


def test_description_is_flattened_and_cleaned():
    assert read_mcmeta(json.dumps({"pack": {"pack_format": 1, "description": ["§aHi ", {"text": "<b>there</b>", "extra": [" you"]}]}}).encode())[0] == "Hi <b>there</b> you"
    assert clean_text("a\u202eb\x07\n c§l") == "ab c"
    deep = {"text": "x"}
    for _ in range(500):
        deep = {"text": "", "extra": [deep]}
    assert len(clean_text(read_mcmeta(json.dumps({"pack": {"pack_format": 1, "description": deep}}, indent=None).encode())[0])) < 10


# --- malicious and malformed zips ---
def zipped(tmp, entries, **kw):
    path = tmp / "evil.zip"
    with zipfile.ZipFile(path, "w", zipfile.ZIP_DEFLATED) as z:
        for name, body in entries:
            z.writestr(name, body, **kw)
    return path


META = json.dumps({"pack": {"pack_format": 34, "description": ""}})


@pytest.mark.parametrize("entries", [
    [("pack.mcmeta", META), ("../../evil.txt", "x")],
    [("pack.mcmeta", META), ("/etc/evil", "x")],
    [("pack.mcmeta", META), ("C:\\evil.txt", "x")],
    [("pack.mcmeta", META), ("assets/run.exe", "MZ")],
    [("pack.mcmeta", META), ("assets/start.bat", "x")],
    [("pack.mcmeta", META), ("assets/x.jar", "PK")],
    [("assets/minecraft/x.png", "x")],
    [("inner/pack.mcmeta", META)],
    [("pack.mcmeta", "{not json")],
    [("pack.mcmeta", '{"pack":{"description":"no format"}}')],
])
def test_bad_resource_packs_are_refused(tmp_path, entries):
    with pytest.raises(ValidationError):
        check_pack_zip(zipped(tmp_path, entries), "resourcepack")


def test_zip_bomb_and_links_are_refused(tmp_path):
    bomb = tmp_path / "bomb.zip"
    with zipfile.ZipFile(bomb, "w", zipfile.ZIP_DEFLATED) as z:
        z.writestr("pack.mcmeta", META)
        z.writestr("big.bin", b"\0" * (5 * 1024 * 1024))
    with pytest.raises(ValidationError):
        check_pack_zip(bomb, "resourcepack")
    link = tmp_path / "link.zip"
    with zipfile.ZipFile(link, "w") as z:
        z.writestr("pack.mcmeta", META)
        info = zipfile.ZipInfo("assets/l")
        info.external_attr = 0o120777 << 16
        z.writestr(info, "/etc/passwd")
    with pytest.raises(ValidationError):
        check_pack_zip(link, "resourcepack")


def test_not_a_zip_and_wrong_kind(tmp_path, pk):
    with pytest.raises(ValidationError):
        check_pack_zip(drop(tmp_path, b"hello"), "resourcepack")
    with pytest.raises(ValidationError):
        check_pack_zip(drop(tmp_path, pack_zip()), "shader")
    assert check_pack_zip(drop(tmp_path, shader_zip()), "shader").has_shaders
    assert check_pack_zip(drop(tmp_path, shader_zip("Pack/shaders/final.fsh")), "shader").has_shaders


def test_drop_install_names_and_duplicates(pk):
    done = pk.install.add(pk.iid, "resourcepack", drop(pk.tmp, pack_zip()), "..\\..\\My <pack>.zip")
    assert done["id"] == "resourcepacks/My _pack_.zip"
    assert (pk.game / done["id"]).is_file() and not list((pk.game / "resourcepacks").glob(".*"))
    assert pk.row(done["id"])["prov"]["state"] == "manual" and pk.row(done["id"])["source"] == "manual"
    with pytest.raises(ValidationError):
        pk.install.add(pk.iid, "resourcepack", drop(pk.tmp, pack_zip()), "again.zip")
    other = pk.install.add(pk.iid, "resourcepack", drop(pk.tmp, pack_zip(files={"a": "b"})), "My _pack_.zip")
    assert other["id"] == "resourcepacks/My _pack_ (2).zip"
    with pytest.raises(ValidationError):
        pk.install.add(pk.iid, "resourcepack", drop(pk.tmp, pack_zip()), "x.jar")


def test_a_damaged_pack_is_listed_with_why_and_cannot_be_turned_on(pk):
    pid = pk.put("resourcepacks", "bad.zip", b"not a zip at all")
    assert pk.row(pid)["problem"]
    with pytest.raises(ValidationError):
        pk.packs.set_enabled(pk.iid, pid, True)


def test_thumbnail_only_for_a_real_png(pk):
    good = pk.put("resourcepacks", "G.zip", pack_zip(files={"pack.png": PNG}))
    bad = pk.put("resourcepacks", "B.zip", pack_zip(files={"pack.png": b"<svg onload=alert(1)>"}))
    assert base64.b64decode(pk.scan.thumbnail(pk.iid, good).split(",", 1)[1]) == PNG
    assert pk.scan.thumbnail(pk.iid, bad) is None


def test_remove_goes_to_the_trash_and_undo_puts_it_back_in_place(pk):
    for n in "AB":
        pk.put("resourcepacks", f"{n}.zip", pack_zip())
        pk.packs.set_enabled(pk.iid, f"resourcepacks/{n}.zip", True)
    change = pk.packs.remove(pk.iid, "resourcepacks/A.zip")
    assert not (pk.game / "resourcepacks/A.zip").exists()
    assert get_option(pk.options(), "resourcePacks") == '["vanilla","file/B.zip"]'
    pk.packs.undo(pk.iid, change)
    assert get_option(pk.options(), "resourcePacks") == '["vanilla","file/A.zip","file/B.zip"]'


def test_a_version_before_113_uses_plain_names():
    assert not uses_file_prefix("1.12.2") and uses_file_prefix("1.13") and uses_file_prefix("26.3") and uses_file_prefix("24w10a")
