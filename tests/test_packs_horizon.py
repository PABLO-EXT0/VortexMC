"""Packs on a Horizon instance, through the real bridge: only what Horizon reads, in the places its docs name."""
import base64
import zipfile

import nativefx as fx
from horizonmodsfx import index, store_of
from nativefx_api import hz, make, wait  # noqa: F401  (hz is a fixture)
from packsfx import pack_zip, shader_zip

TOML = 'schema = 1\nid = "gold"\nname = "Golden"\nversion = "{v}"\napi = "0.1"\n[[post]]\nfile = "post.wgsl"\n'


def hshader(path, version="1.0.0"):
    with zipfile.ZipFile(path, "w") as z:
        z.writestr("horizon-shaders.toml", TOML.format(v=version))
        z.writestr("post.wgsl", "fn post() {}")
    return path


def b64(raw):
    return base64.b64encode(raw).decode()


def ok(reply):
    assert reply["ok"], reply
    return reply["data"]


def test_resource_pack_and_hshader_go_where_the_docs_say(hz):
    iid = make(hz)
    game = hz.game.instances.game_dir(iid)
    api = hz.api
    added = ok(api.add_pack_dropped(iid, "resourcepack", "Faithful.zip", b64(pack_zip({"pack": {"min_format": 97, "max_format": 97, "description": "x"}}))))
    assert added["id"] == "resourcepacks/Faithful.zip" and (game / added["id"]).is_file()
    shader = ok(api.add_pack_dropped(iid, "shader", "gold.hshader", b64(hshader(hz.tmp / "gold.hshader").read_bytes())))
    assert (game / "shaderpacks/gold.hshader").is_file() and shader["title"] == "Golden"
    view = ok(api.packs_view(iid))
    assert view["format"] == 97 and view["engine"]["engine"] == "horizon" and view["resource"][0]["compat"] == "ok"
    assert [s["file"] for s in view["shader"]] == ["gold.hshader"]
    ok(api.set_pack_enabled(iid, added["id"], True))
    assert 'resourcePacks:["vanilla","file/Faithful.zip"]' in (game / "options.txt").read_text(encoding="utf-8")


def test_the_pick_is_written_to_horizon_graphics_and_nothing_else_changes(hz):
    iid = make(hz)
    game = hz.game.instances.game_dir(iid)
    (game / "horizon-graphics.txt").write_text("lodDistance:32\nshaderPack:Ignored.zip\npickedShaderPack:\nbatteryMode:false\n", encoding="utf-8")
    ok(hz.api.add_pack_dropped(iid, "shader", "gold.hshader", b64(hshader(hz.tmp / "g.hshader").read_bytes())))
    ok(hz.api.set_active_shader(iid, "shaderpacks/gold.hshader"))
    assert (game / "horizon-graphics.txt").read_text(encoding="utf-8") == "lodDistance:32\nshaderPack:Ignored.zip\npickedShaderPack:gold.hshader\nbatteryMode:false\n"
    view = ok(hz.api.packs_view(iid))
    assert view["active"] == "gold.hshader" and view["shader"][0]["active"]
    ok(hz.api.set_active_shader(iid, ""))
    assert "pickedShaderPack:\n" in (game / "horizon-graphics.txt").read_text(encoding="utf-8")


def test_a_nightly_instance_has_packs_too(hz):
    iid = hz.game.instances.create("N", "26.3", kind="horizon", channel="nightly")["id"]
    ok(hz.api.add_pack_dropped(iid, "resourcepack", "A.zip", b64(pack_zip())))
    assert ok(hz.api.packs_view(iid))["resource"][0]["file"] == "A.zip"


def test_shader_zip_and_java_mods_are_refused(hz):
    iid = make(hz)
    assert not hz.api.add_pack_dropped(iid, "shader", "s.zip", b64(shader_zip()))["ok"]
    assert not hz.api.add_pack_dropped(iid, "resourcepack", "x.jar", b64(pack_zip()))["ok"]


def test_removing_the_active_hshader_clears_the_pick_and_undo_restores_it(hz):
    iid = make(hz)
    game = hz.game.instances.game_dir(iid)
    ok(hz.api.add_pack_dropped(iid, "shader", "gold.hshader", b64(hshader(hz.tmp / "g.hshader").read_bytes())))
    ok(hz.api.set_active_shader(iid, "shaderpacks/gold.hshader"))
    change = ok(hz.api.remove_pack(iid, "shaderpacks/gold.hshader"))
    assert not (game / "shaderpacks/gold.hshader").exists() and ok(hz.api.packs_view(iid))["active"] == ""
    ok(hz.api.undo_pack_change(iid, change))
    assert ok(hz.api.packs_view(iid))["active"] == "gold.hshader"


def rp_project(hz, versions):
    url = "https://github.com/someone/pack/releases/download/{0}/{1}"
    entry, files = None, {}
    for version, body in versions:
        path = hz.tmp / f"pack-{version}.zip"
        path.write_bytes(body)
        one = fx.registry_entry(path, "softstone", url.format(version, path.name), kind="resourcepack", version=version)
        files[one["versions"][0]["file"]["sha256"]] = path
        entry = {**one, "versions": [*(entry["versions"] if entry else []), one["versions"][0]]}
    return entry, files


def test_registry_resource_pack_install_update_and_rollback(hz):
    iid = make(hz)
    game = hz.game.instances.game_dir(iid)
    old, new = pack_zip(), pack_zip(files={"a": "b"})
    entry, files = rp_project(hz, [("1.0", old)])
    index(hz, [entry])
    hz.native.registry._fetch = lambda project, version, task, span: files[version["file"]["sha256"]]
    wait(hz, ok(hz.api.horizon_registry_install(iid, ["softstone"])))
    pid = "resourcepacks/pack-1.0.zip"
    row = ok(hz.api.packs_view(iid))["resource"][0]
    assert row["id"] == pid and row["prov"]["state"] == "verified" and row["source"] == "registry"
    ok(hz.api.set_pack_enabled(iid, pid, True))
    entry2, files2 = rp_project(hz, [("2.0", new), ("1.0", old)])
    index(hz, [entry2])
    files.update(files2)
    assert [u["version"] for u in ok(hz.api.check_pack_updates(iid))["updates"]] == ["2.0"]
    end = wait(hz, ok(hz.api.update_packs(iid, [])))
    change = end["public"]["change_id"]
    assert 'file/pack-2.0.zip' in (game / "options.txt").read_text(encoding="utf-8") and not (game / pid).exists()
    ok(hz.api.undo_pack_change(iid, change))
    assert 'file/pack-1.0.zip' in (game / "options.txt").read_text(encoding="utf-8") and (game / pid).read_bytes() == old
    assert ok(hz.api.packs_view(iid))["resource"][0]["prov"]["state"] == "verified"


def test_a_tampered_registry_pack_is_refused_before_it_moves(hz):
    iid = make(hz)
    game = hz.game.instances.game_dir(iid)
    entry, files = rp_project(hz, [("1.0", pack_zip())])
    index(hz, [entry])
    sha = entry["versions"][0]["file"]["sha256"]
    files[sha].write_bytes(pack_zip(files={"evil": "x"}))
    hz.native.registry._fetch = lambda project, version, task, span: files[sha]
    task = ok(hz.api.horizon_registry_install(iid, ["softstone"]))
    assert wait(hz, task)["state"] == "error"
    assert not list(game.glob("resourcepacks/*.zip"))


def test_the_store_lists_only_its_own_kinds(hz):
    iid = make(hz)
    ok(hz.api.add_pack_dropped(iid, "resourcepack", "A.zip", b64(pack_zip())))
    assert all(r["kind"] != "resourcepack" for r in store_of(hz, iid).rows())
