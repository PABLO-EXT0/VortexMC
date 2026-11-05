"""The Packs page: the active shader, presets, and everything through the Discover pipeline (updates, rollback, provenance)."""
import json

import pytest

from packsfx import pack_zip, pk, publish_pack, shader_zip, task, world  # noqa: F401  (fixtures)
from vortexmc.core.errors import NotFoundError, ValidationError
from vortexmc.core.textconfig import get_option, parse_list


# --- shader packs ---
def iris(pk, on=True):
    pk.put("mods", "iris-fabric-1.8.jar" + ("" if on else ".disabled"), pack_zip(False, {"fabric.mod.json": json.dumps({"schemaVersion": 1, "id": "iris", "version": "1"})}))


def test_engine_by_loader(pk):
    get = lambda **kw: pk.engines._offer({"mc_version": "1.21.1", **kw})   # noqa: E731
    assert get(loader="fabric") == get(loader="quilt") == get(loader="neoforge") == "iris"
    assert get(loader="forge") == "optifine" and get(loader="") == "loader"
    assert pk.engines._offer({"mc_version": "1.12.2", "loader": "fabric"}) == "optifine"
    assert pk.packs.view(pk.iid)["engine"] == {"engine": "", "state": "missing", "offer": "iris"}
    iris(pk, on=False)
    assert pk.packs.view(pk.iid)["engine"]["state"] == "off"


def test_switching_with_iris_keeps_the_rest_of_its_file(pk):
    iris(pk)
    a = pk.put("shaderpacks", "A.zip", shader_zip())
    pk.put("shaderpacks", "B.zip", shader_zip("shaders/x.fsh"))
    config = pk.game / "config/iris.properties"
    config.parent.mkdir(parents=True, exist_ok=True)
    config.write_text("#keep me\nmaxShadowRenderDistance=32\nshaderPack=B.zip\nenableShaders=false\n", encoding="latin-1")
    assert pk.packs.view(pk.iid)["active"] == ""
    pk.packs.set_active_shader(pk.iid, a)
    view = pk.packs.view(pk.iid)
    assert view["active"] == "A.zip" and [s["file"] for s in view["shader"] if s["active"]] == ["A.zip"]
    text = config.read_text(encoding="latin-1")
    assert text == "#keep me\nmaxShadowRenderDistance=32\nshaderPack=A.zip\nenableShaders=true\n"
    pk.packs.set_active_shader(pk.iid, "")
    assert pk.packs.view(pk.iid)["active"] == ""


def test_optifine_file(pk):
    pk.put("mods", "OptiFine_1.21.1_HD_U.jar", pack_zip(False, {"a": "b"}))
    a = pk.put("shaderpacks", "A.zip", shader_zip())
    assert pk.packs.view(pk.iid)["engine"]["engine"] == "optifine"
    pk.packs.set_active_shader(pk.iid, a)
    assert "shaderPack=A.zip" in (pk.game / "optionsshaders.txt").read_text(encoding="latin-1")
    pk.packs.set_active_shader(pk.iid, "")
    assert pk.packs.view(pk.iid)["active"] == "" and "shaderPack=OFF" in (pk.game / "optionsshaders.txt").read_text(encoding="latin-1")


def test_no_engine_refuses_to_switch(pk):
    with pytest.raises(ValidationError):
        pk.packs.set_active_shader(pk.iid, "")


def test_preset_apply_and_restore(pk):
    iris(pk)
    a, b = pk.put("shaderpacks", "A.zip", shader_zip()), pk.put("shaderpacks", "B.zip", shader_zip("shaders/x.fsh"))
    settings = pk.game / "shaderpacks/A.zip.txt"
    pk.packs.set_active_shader(pk.iid, a)
    settings.write_bytes(b"#Mon\nSHADOWS=true\nCAF\xe9=1\n")
    saved = pk.packs.save_preset(pk.iid, "  Pretty <b> ")
    assert saved["pack"] == "A.zip"
    settings.write_bytes(b"SHADOWS=false\n")
    pk.packs.set_active_shader(pk.iid, b)
    pk.packs.apply_preset(pk.iid, saved["id"])
    view = pk.packs.view(pk.iid)
    assert view["active"] == "A.zip" and settings.read_bytes() == b"#Mon\nSHADOWS=true\nCAF\xe9=1\n"
    assert view["previous"] == "B.zip" and view["presets"][0]["name"] == "Pretty <b>"
    pk.packs.restore_preset(pk.iid)
    view = pk.packs.view(pk.iid)
    assert view["active"] == "B.zip" and view["previous"] == ""
    with pytest.raises(NotFoundError):
        pk.packs.restore_preset(pk.iid)


def test_preset_without_settings_clears_them_and_the_same_name_replaces(pk):
    iris(pk)
    a = pk.put("shaderpacks", "A.zip", shader_zip())
    pk.packs.set_active_shader(pk.iid, a)
    first = pk.packs.save_preset(pk.iid, "Plain")
    assert pk.packs.save_preset(pk.iid, "plain")["id"] == first["id"]
    settings = pk.game / "shaderpacks/A.zip.txt"
    settings.write_text("X=1", encoding="latin-1")
    pk.packs.apply_preset(pk.iid, first["id"])
    assert not settings.exists()


def test_preset_needs_its_pack_and_a_tampered_one_is_ignored(pk):
    iris(pk)
    a = pk.put("shaderpacks", "A.zip", shader_zip())
    pk.packs.set_active_shader(pk.iid, a)
    saved = pk.packs.save_preset(pk.iid, "One")
    root = pk.game / ".vortex/shader-presets"
    (root / f"{saved['id']}.json").write_text(json.dumps({"name": "evil", "pack": "../../x", "settings": ""}), encoding="utf-8")
    assert pk.packs.view(pk.iid)["presets"] == []
    with pytest.raises(NotFoundError):
        pk.packs.apply_preset(pk.iid, saved["id"])
    with pytest.raises(ValidationError):
        pk.packs.apply_preset(pk.iid, "../../etc")
    saved = pk.packs.save_preset(pk.iid, "Two")
    (pk.game / "shaderpacks/A.zip").unlink()
    with pytest.raises(NotFoundError):
        pk.packs.apply_preset(pk.iid, saved["id"])


def test_removing_the_active_shader_turns_shaders_off_and_undo_turns_it_back_on(pk):
    iris(pk)
    a = pk.put("shaderpacks", "A.zip", shader_zip())
    pk.packs.set_active_shader(pk.iid, a)
    change = pk.packs.remove(pk.iid, a)
    assert pk.packs.view(pk.iid)["active"] == ""
    pk.packs.undo(pk.iid, change)
    assert pk.packs.view(pk.iid)["active"] == "A.zip"


# --- through Discover: updates, rollback, provenance ---
def test_install_update_rollback_keeps_order_and_marks(pk):
    old, new = pack_zip(), pack_zip(files={"a": "new"})
    publish_pack(pk.w, "RRR", "resourcepack", old, new)
    pk.w.content.install(pk.iid, "modrinth", "RRR", "resourcepack", "p1", "", True, task())
    other = pk.put("resourcepacks", "Other.zip", pack_zip(files={"z": "z"}))
    first = "resourcepacks/RRR-1.zip"
    pk.packs.set_enabled(pk.iid, first, True)
    pk.packs.set_enabled(pk.iid, other, True)
    assert pk.row(first)["prov"]["state"] == "verified" and pk.row(first)["version"] == "1.0"
    found = pk.updates.check(pk.iid)
    assert [u["version"] for u in found["updates"]] == ["2.0"]
    done = pk.updates.update(pk.iid, [], task())
    assert done["updated"] == 1
    assert parse_list(get_option(pk.options(), "resourcePacks")) == ["vanilla", "file/RRR-2.zip", "file/Other.zip"]
    assert not (pk.game / first).exists() and pk.updates.check(pk.iid)["updates"] == []
    view = pk.packs.view(pk.iid)
    assert view["history"][0]["id"] == done["change_id"]
    assert not any(c["id"] == done["change_id"] for c in pk.mods.list(pk.iid)["history"])
    pk.packs.undo(pk.iid, done["change_id"])
    assert parse_list(get_option(pk.options(), "resourcePacks")) == ["vanilla", "file/RRR-1.zip", "file/Other.zip"]
    assert (pk.game / first).is_file() and pk.row(first)["prov"]["state"] == "verified"


def test_hash_drift_shows_on_the_row(pk):
    publish_pack(pk.w, "RRR", "resourcepack", pack_zip(), pack_zip(files={"a": "b"}))
    pk.w.content.install(pk.iid, "modrinth", "RRR", "resourcepack", "p1", "", True, task())
    (pk.game / "resourcepacks/RRR-1.zip").write_bytes(pack_zip(files={"edited": "yes"}))
    assert pk.row("resourcepacks/RRR-1.zip")["prov"]["state"] == "modified"


def test_shader_update_carries_the_active_pack_settings_and_presets(pk):
    iris(pk)
    publish_pack(pk.w, "SSS", "shader", shader_zip(), shader_zip("shaders/y.fsh"))
    pk.w.content.install(pk.iid, "modrinth", "SSS", "shader", "p1", "", True, task())
    pk.packs.set_active_shader(pk.iid, "shaderpacks/SSS-1.zip")
    (pk.game / "shaderpacks/SSS-1.zip.txt").write_text("X=1\n", encoding="latin-1")
    preset = pk.packs.save_preset(pk.iid, "Mine")
    done = pk.updates.update(pk.iid, [], task())
    view = pk.packs.view(pk.iid)
    assert view["active"] == "SSS-2.zip" and view["presets"][0]["pack"] == "SSS-2.zip"
    assert (pk.game / "shaderpacks/SSS-2.zip.txt").read_text(encoding="latin-1") == "X=1\n"
    pk.packs.apply_preset(pk.iid, preset["id"])
    pk.packs.undo(pk.iid, done["change_id"])
    assert pk.packs.view(pk.iid)["active"] == "SSS-1.zip"


def test_version_switch_is_undoable(pk):
    publish_pack(pk.w, "RRR", "resourcepack", pack_zip(), pack_zip(files={"a": "b"}))
    pk.w.content.install(pk.iid, "modrinth", "RRR", "resourcepack", "p2", "", True, task())
    pk.packs.set_enabled(pk.iid, "resourcepacks/RRR-2.zip", True)
    done = pk.updates.switch(pk.iid, "resourcepacks/RRR-2.zip", "p1", False, task())
    assert parse_list(get_option(pk.options(), "resourcePacks")) == ["vanilla", "file/RRR-1.zip"]
    pk.packs.undo(pk.iid, done["change_id"])
    assert parse_list(get_option(pk.options(), "resourcePacks")) == ["vanilla", "file/RRR-2.zip"]
    with pytest.raises(ValidationError):
        pk.updates.switch(pk.iid, "resourcepacks/Other.zip", "p1", False, task())


def test_iris_comes_with_its_dependency_through_the_planner(pk):
    from contentfx import j, mver
    h = pk.w.server.base
    pk.w.server.files["/v2/project/iris/version"] = j([mver("i1", "YL57xq9U", "1.8", deps=(("AANobbMI",),), filename="iris-1.8.jar", host=h)])
    pk.w.server.files["/v2/project/AANobbMI/version"] = j([mver("s1", "AANobbMI", "0.6", filename="sodium-0.6.jar", host=h)])
    from contentfx import JAR
    pk.w.server.files["/cdn/iris-1.8.jar"] = JAR
    pk.w.server.files["/cdn/sodium-0.6.jar"] = JAR
    assert pk.engines.lookup(pk.w.instance)["version"] == "1.8"
    pk.updates.install_engine(pk.iid, task())
    assert (pk.game / "mods/iris-1.8.jar").is_file() and (pk.game / "mods/sodium-0.6.jar").is_file()
