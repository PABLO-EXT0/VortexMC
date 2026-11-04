"""Mod manager: jar metadata, turning mods on/off, delete + undo, update checks, update-all, version switch."""
import io
import json
import zipfile

import pytest

from contentfx import JAR, j, publish_alpha as _publish, run_install, world  # noqa: F401  (world is a fixture)
from vortexmc.core.errors import NotFoundError, ValidationError
from vortexmc.core.events import EventBus
from vortexmc.core.tasks import Task
from vortexmc.services.mod_updates import ModUpdates
from vortexmc.services.mods import Mods
from vortexmc.services.modmeta import read_mod


def publish_alpha(w, deps=(("BBB",),)):
    """Like contentfx.publish_alpha, and every version is also served by id (the planner fetches pinned ones)."""
    _publish(w, deps)
    w.server.files["/cdn/AAA-1.0.jar"] = JAR
    for v in json.loads(w.server.files["/v2/project/AAA/version"]):
        w.server.files[f"/v2/version/{v['id']}"] = j(v)


def jar(files: dict) -> bytes:
    buf = io.BytesIO()
    with zipfile.ZipFile(buf, "w") as z:
        for name, body in files.items():
            z.writestr(name, body if isinstance(body, (bytes, str)) else json.dumps(body))
    return buf.getvalue()


def fabric(mid, depends=None, breaks=None, provides=(), name=None, version="1.0", env="*"):
    return jar({"fabric.mod.json": {"schemaVersion": 1, "id": mid, "version": version, "name": name or mid.title(),
                                    "depends": depends or {}, "breaks": breaks or {}, "provides": list(provides), "environment": env}})


FORGE = b'''modLoader="javafml"
[[mods]]
modId="forgey"
version="${file.jarVersion}"
displayName="Forgey"
[[dependencies.forgey]]
modId="forge"
mandatory=true
[[dependencies.forgey]]
modId="coolapi"
mandatory=true
[[dependencies.forgey]]
modId="optional_one"
mandatory=false
'''


@pytest.fixture
def mm(world):  # noqa: F811
    mods = Mods(world.instances, world.content.store, world.content.snapshots, lambda i: i in world.active)
    return type("M", (), {"w": world, "mods": mods, "updates": ModUpdates(world.content, mods),
                          "dir": world.instances.game_dir(world.instance["id"]) / "mods", "id": world.instance["id"]})


def put(mm, name, data):
    mm.dir.mkdir(parents=True, exist_ok=True)
    (mm.dir / name).write_bytes(data)


def run(fn, *args):
    return fn(*args, Task("t", EventBus()))


# --- metadata ---
def test_reads_each_loader_and_nested_ids(tmp_path):
    nested = fabric("fabric-api-base")
    f = tmp_path / "a.jar"
    f.write_bytes(jar({"fabric.mod.json": {"id": "fabric-api", "version": "1", "provides": ["fabric"], "depends": {"minecraft": "*", "other": "1"}},
                       "META-INF/jars/base.jar": nested}))
    m = read_mod(f)["variants"]["fabric"]
    assert m["ids"] == ["fabric-api", "fabric", "fabric-api-base"] and m["depends"] == ["minecraft", "other"]
    q = tmp_path / "q.jar"
    q.write_bytes(jar({"quilt.mod.json": {"quilt_loader": {"id": "qmod", "version": "2", "depends": ["x", {"id": "y", "optional": True}],
                                                          "metadata": {"name": "Q Mod"}}}}))
    assert read_mod(q)["variants"]["quilt"]["depends"] == ["x"]
    g = tmp_path / "g.jar"
    g.write_bytes(jar({"META-INF/mods.toml": FORGE}))
    meta = read_mod(g)["variants"]["forge"]
    assert meta["id"] == "forgey" and meta["version"] == "" and meta["depends"] == ["forge", "coolapi"]


def test_bad_or_hostile_jars_never_raise(tmp_path):
    (tmp_path / "bad.jar").write_bytes(b"not a zip")
    assert read_mod(tmp_path / "bad.jar")["error"]
    big = tmp_path / "big.jar"
    big.write_bytes(jar({"fabric.mod.json": '{"id":"x","pad":"' + "a" * (2 << 20) + '"}'}))
    assert read_mod(big) == {"variants": {}, "error": None}  # over the metadata cap: ignored
    ugly = tmp_path / "ugly.jar"
    ugly.write_bytes(jar({"fabric.mod.json": {"id": "../../etc", "depends": {"a b": "*"}}}))
    assert read_mod(ugly)["variants"] == {}


# --- listing, toggling, deleting ---
def test_list_toggle_and_paths_are_checked(mm):
    put(mm, "a.jar", fabric("alpha", version="1.2"))
    put(mm, "b.jar.disabled", fabric("beta"))
    listing = mm.mods.list(mm.id)
    rows = {r["path"]: r for r in listing["mods"]}
    assert rows["mods/a.jar"]["enabled"] and rows["mods/a.jar"]["version"] == "1.2" and rows["mods/a.jar"]["title"] == "Alpha"
    assert not rows["mods/b.jar"]["enabled"]
    mm.mods.toggle(mm.id, "mods/a.jar", False)
    assert (mm.dir / "a.jar.disabled").is_file() and not (mm.dir / "a.jar").exists()
    mm.mods.toggle(mm.id, "mods/a.jar", True)
    assert (mm.dir / "a.jar").is_file()
    for bad in ("../x.jar", "mods/../x.jar", "mods/sub/x.jar", "mods/x.txt", "/etc/passwd", "mods/c:evil.jar"):
        with pytest.raises(ValidationError):
            mm.mods.toggle(mm.id, bad, False)
    with pytest.raises(NotFoundError):
        mm.mods.toggle(mm.id, "mods/missing.jar", False)


def test_toggle_refuses_when_name_taken_and_when_game_runs(mm):
    put(mm, "a.jar", fabric("alpha"))
    put(mm, "a.jar.disabled", fabric("alpha"))
    with pytest.raises(ValidationError, match="already exists"):
        mm.mods.toggle(mm.id, "mods/a.jar", False)
    mm.w.active.add(mm.id)
    with pytest.raises(ValidationError, match="Stop the game"):
        mm.mods.delete(mm.id, "mods/a.jar")


def test_horizon_instances_have_no_mods(mm):
    h = mm.w.instances.create("H", "26.3", kind="horizon")
    with pytest.raises(ValidationError, match="Horizon"):
        mm.mods.list(h["id"])


def test_delete_then_undo_restores_file_and_record(mm):
    publish_alpha(mm.w)
    run_install(mm.w, version_id="a1")
    path = "mods/AAA-1.0.jar"
    entry = mm.w.content.store.read(mm.id)[path]
    change = mm.mods.delete(mm.id, path)
    assert not (mm.dir / "AAA-1.0.jar").exists() and path not in mm.w.content.store.read(mm.id)
    assert mm.mods.list(mm.id)["history"][0]["id"] == change
    mm.mods.undo(mm.id, change)
    assert (mm.dir / "AAA-1.0.jar").read_bytes() == JAR
    assert mm.w.content.store.read(mm.id)[path] == entry
    with pytest.raises(NotFoundError):
        mm.mods.undo(mm.id, change)  # a change can be undone once


def test_undo_of_a_disabled_mod_stays_disabled(mm):
    put(mm, "a.jar.disabled", fabric("alpha"))
    change = mm.mods.delete(mm.id, "mods/a.jar")
    mm.mods.undo(mm.id, change)
    assert (mm.dir / "a.jar.disabled").is_file() and not (mm.dir / "a.jar").exists()


# --- updates ---
def test_update_all_replaces_adds_dependency_and_undo_rolls_back(mm):
    publish_alpha(mm.w)
    run_install(mm.w, version_id="a1")
    found = mm.updates.check(mm.id)
    assert [u["version_id"] for u in found["updates"]] == ["a2"] and found["updates"][0]["current"] == "1.0"
    out = run(mm.updates.update, mm.id, [])
    assert out == {"updated": 1, "skipped": []}
    assert sorted(p.name for p in mm.dir.iterdir()) == ["AAA-2.0.jar", "BBB-1.0.jar"]
    assert mm.updates.check(mm.id)["updates"] == []
    change = mm.mods.list(mm.id)["history"][0]
    assert change["label"].startswith("Updated")
    mm.mods.undo(mm.id, change["id"])
    assert sorted(p.name for p in mm.dir.iterdir()) == ["AAA-1.0.jar"]
    assert set(mm.w.content.store.read(mm.id)) == {"mods/AAA-1.0.jar"}


def test_update_keeps_a_turned_off_mod_off(mm):
    publish_alpha(mm.w, deps=())
    run_install(mm.w, version_id="a1")
    mm.mods.toggle(mm.id, "mods/AAA-1.0.jar", False)
    assert mm.updates.check(mm.id)["updates"]  # still found while turned off
    run(mm.updates.update, mm.id, ["mods/AAA-1.0.jar"])
    assert [p.name for p in mm.dir.iterdir()] == ["AAA-2.0.jar.disabled"]
    assert "mods/AAA-2.0.jar" in mm.w.content.store.read(mm.id)


def test_update_selected_only_and_nothing_to_do(mm):
    publish_alpha(mm.w, deps=())
    run_install(mm.w, version_id="a1")
    assert run(mm.updates.update, mm.id, ["mods/other.jar"])["updated"] == 0
    assert (mm.dir / "AAA-1.0.jar").exists()


def test_version_switch_can_go_back_and_is_undoable(mm):
    publish_alpha(mm.w, deps=())
    run_install(mm.w, version_id="a2")
    run_install(mm.w, version_id="a1", force=True)  # downgrade through the same path the switcher uses
    assert [p.name for p in mm.dir.iterdir()] == ["AAA-1.0.jar"]
    assert mm.w.content.store.read(mm.id)["mods/AAA-1.0.jar"]["version_id"] == "a1"
    assert mm.mods.list(mm.id)["history"][0]["files"] == 2
    mm.mods.undo(mm.id, mm.mods.list(mm.id)["history"][0]["id"])
    assert [p.name for p in mm.dir.iterdir()] == ["AAA-2.0.jar"]


def test_history_keeps_only_the_newest_changes(mm):
    for n in range(14):
        put(mm, f"m{n}.jar", fabric(f"m{n}"))
        mm.mods.delete(mm.id, f"mods/m{n}.jar")
    assert len(mm.mods.list(mm.id)["history"]) == 10


# --- problems found from metadata: only duplicates ---
def codes(mm):
    return {f["code"]: f for f in mm.mods.list(mm.id)["issues"]}


def test_duplicate_versions_of_one_mod_are_reported_with_a_fix(mm):
    put(mm, "a1.jar", fabric("alpha", name="Alpha", version="1.0"))
    put(mm, "a2.jar", fabric("alpha", name="Alpha", version="2.0"))
    f = codes(mm)["duplicate"]
    assert f["level"] == "warning" and len(f["paths"]) == 2 and f["fix"]["type"] == "disable"
    mm.mods.toggle(mm.id, f["fix"]["path"], False)
    assert codes(mm) == {}


def test_no_alerts_for_conflicts_dependencies_or_loaders(mm):
    # Sodium-style "breaks" entries, an unmet dependency, a Forge jar and a damaged jar: none raise an alert
    put(mm, "x.jar", fabric("xmod", breaks={"beta": "<1.0"}, depends={"needed": "*"}))
    put(mm, "b.jar", fabric("beta"))
    put(mm, "f.jar", jar({"META-INF/mods.toml": FORGE}))
    put(mm, "broken.jar", b"junk")
    assert codes(mm) == {}


def test_turned_off_copy_is_not_a_duplicate(mm):
    put(mm, "a1.jar", fabric("alpha"))
    put(mm, "a2.jar.disabled", fabric("alpha"))
    assert codes(mm) == {}


def test_quilt_instance_accepts_fabric_duplicates(mm):
    mm.w.instances.set_loader(mm.id, "quilt", "0.26.0")
    put(mm, "a1.jar", fabric("alpha"))
    put(mm, "a2.jar", fabric("alpha"))
    assert "duplicate" in codes(mm)


# --- bridge ---
def test_bridge_validates_arguments_and_wraps_errors(ctx):
    from vortexmc.api import Api
    api = Api(ctx)
    inst = api._game.instances.create("T", "1.21.1", loader="fabric", loader_version="0.16.9")
    iid = inst["id"]
    assert api.list_mods(iid)["data"]["mods"] == []
    for call in (lambda: api.set_mod_enabled(iid, "mods/a.jar", "yes"), lambda: api.set_mod_enabled(iid, "../a.jar", True),
                 lambda: api.update_mods(iid, "mods/a.jar"), lambda: api.update_mods(iid, [1]), lambda: api.update_mods(iid, ["x"] * 501),
                 lambda: api.remove_mod(iid, "mods/nope.jar"), lambda: api.undo_mod_change(iid, "../x"),
                 lambda: api.switch_mod_version(iid, "mods/a.jar", "v1"), lambda: api.list_mods("../../etc")):
        res = call()
        assert res["ok"] is False and res["error"]["code"] != "internal", res
