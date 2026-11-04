"""Modpacks: parsing, safety, resolving, install, update planning and update/undo, export. Local fake sites only."""
import hashlib
import io
import json
import zipfile
from types import SimpleNamespace

import pytest

from contentfx import JAR, LIB, j, mver, sha1, world  # noqa: F401
from vortexmc.core.errors import ValidationError
from vortexmc.core.events import EventBus
from vortexmc.core.tasks import Task
from vortexmc.services.modpack_export import Exporter
from vortexmc.services.modpack_formats import read_pack
from vortexmc.services.modpack_resolve import attribution, resolve
from vortexmc.services.modpack_state import plan_update, read_record
from vortexmc.services.modpack_update import ModpackUpdates
from vortexmc.services.modpacks import Modpacks

NEWJAR = b"PK\x03\x04 pretend new jar " * 400


def s512(b):
    return hashlib.sha512(b).hexdigest()


def mr_entry(path, body, url, env=None):
    return {"path": path, "hashes": {"sha1": sha1(body), "sha512": s512(body)}, "downloads": [url], "fileSize": len(body), **({"env": env} if env else {})}


def build(path, index=None, extra=(), name="modrinth.index.json"):
    with zipfile.ZipFile(path, "w", zipfile.ZIP_DEFLATED) as zf:
        if index is not None:
            zf.writestr(name, json.dumps(index))
        for n, d in extra:
            zf.writestr(n, d)
    return path


def index(files, mc="1.21.1", **deps):
    return {"formatVersion": 1, "game": "minecraft", "versionId": "1.0", "name": "Quiet Pack", "files": files,
            "dependencies": {"minecraft": mc, "fabric-loader": "0.16.9", **deps}}


def pack_bytes(tmp_path, files, extra=(), tag="p"):
    p = build(tmp_path / f"{tag}.mrpack", index(files), extra)
    return p.read_bytes()


@pytest.fixture
def packs(world):
    mojang = SimpleNamespace(entry=lambda v: {})
    meta = SimpleNamespace(resolve=lambda loader, mc, v: {"version": v or "0.16.9"})
    m = Modpacks(world.paths, world.content.dl, world.instances, world.content, mojang, meta, lambda i: i in world.active,
                 archive_host_ok=lambda u: True, pack_host_ok=lambda fmt, u: True)
    return m


def run(fn, *a):
    return fn(*a, Task("t", EventBus()))


# --- parsing and safety ---
def test_reads_mrpack_and_overrides(tmp_path):
    p = build(tmp_path / "a.mrpack", index([mr_entry("mods/a.jar", JAR, "https://cdn.modrinth.com/data/AAA/versions/v1/a.jar", {"client": "optional", "server": "required"})]),
              [("overrides/config/a.toml", "x=1"), ("client-overrides/options.txt", "y"), ("server-overrides/s.txt", "z"), ("overrides/run.bat", "echo")])
    pack = read_pack(p)
    assert (pack["format"], pack["mc_version"], pack["loader"], pack["loader_version"]) == ("mrpack", "1.21.1", "fabric", "0.16.9")
    assert pack["files"][0]["client"] == "optional"
    assert sorted(o["path"] for o in pack["overrides"]) == ["config/a.toml", "options.txt", "run.bat"]


def test_reads_curseforge(tmp_path):
    manifest = {"manifestType": "minecraftModpack", "name": "CF", "version": "2", "author": "me", "minecraft": {"version": "1.20.1", "modLoaders": [{"id": "forge-47.2.0", "primary": True}]},
                "files": [{"projectID": 10, "fileID": 20, "required": True}, {"projectID": 11, "fileID": 21, "required": False}], "overrides": "overrides"}
    pack = read_pack(build(tmp_path / "c.zip", manifest, [("overrides/a.txt", "1")], "manifest.json"))
    assert (pack["format"], pack["loader"], pack["loader_version"]) == ("curseforge", "forge", "47.2.0")
    assert [f["required"] for f in pack["cf_files"]] == [True, False]


@pytest.mark.parametrize("mutate,why", [
    (lambda i: i["files"].__setitem__(0, {**i["files"][0], "path": "../evil.jar"}), "unsafe"),
    (lambda i: i["files"].__setitem__(0, {**i["files"][0], "path": ".vortex/modpack.json"}), "reserved"),
    (lambda i: i["files"][0].__setitem__("hashes", {"sha1": "zz"}), "checksum"),
    (lambda i: i["files"][0].__setitem__("downloads", []), "link"),
    (lambda i: i.__setitem__("formatVersion", 2), "format"),
    (lambda i: i["dependencies"].__setitem__("minecraft", "../1"), "mc"),
])
def test_bad_index_is_refused(tmp_path, mutate, why):
    idx = index([mr_entry("mods/a.jar", JAR, "https://cdn.modrinth.com/x")])
    mutate(idx)
    with pytest.raises(ValidationError):
        read_pack(build(tmp_path / "b.mrpack", idx))


def test_not_a_pack_or_not_a_zip(tmp_path):
    with pytest.raises(ValidationError):
        read_pack(build(tmp_path / "e.mrpack", None, [("x.txt", "1")]))
    (tmp_path / "n.mrpack").write_bytes(b"not a zip")
    with pytest.raises(ValidationError):
        read_pack(tmp_path / "n.mrpack")


def test_zip_slip_override_is_refused(tmp_path):
    p = build(tmp_path / "s.mrpack", index([]), [("overrides/../../escape.txt", "x")])
    with pytest.raises(ValidationError):
        read_pack(p)


# --- resolving ---
def test_attribution():
    assert attribution("https://cdn.modrinth.com/data/AAA/versions/v1/a.jar") == ("modrinth", "AAA", "v1")
    assert attribution("https://example.com/data/AAA/versions/v1/a.jar") == ("modpack", "", "")


def test_untrusted_download_host_is_skipped_not_fetched(tmp_path):
    pack = read_pack(build(tmp_path / "h.mrpack", index([mr_entry("mods/a.jar", JAR, "https://evil.example/a.jar")])))
    res = resolve(pack, {})
    assert res["items"] == [] and res["skipped"][0]["code"] == "bad_host"


def test_curseforge_manual_download_and_missing_are_skipped(tmp_path):
    pack = {"format": "curseforge", "cf_files": [{"project_id": "1", "file_id": "10", "required": True}, {"project_id": "2", "file_id": "11", "required": True},
                                                  {"project_id": "3", "file_id": "12", "required": True}]}
    files = {"10": {"project_id": "1", "name": "a.jar", "url": "https://edge.forgecdn.net/files/a.jar", "size": 5, "sha1": "a" * 40, "available": True},
             "11": {"project_id": "2", "name": "b.jar", "url": None, "size": 5, "sha1": "b" * 40, "available": True}}
    projects = {"1": {"name": "One", "class_id": 6, "page": ""}, "2": {"name": "Two", "class_id": 6, "page": ""}}
    cf = SimpleNamespace(files_by_ids=lambda ids: files, projects_by_ids=lambda ids: projects)
    res = resolve(pack, {"curseforge": cf})
    assert [i["title"] for i in res["items"]] == ["One"]
    assert sorted(s["code"] for s in res["skipped"]) == ["manual_download", "missing"]


# --- install ---
def site(world, tmp_path):
    h = world.server.base
    world.server.files["/cdn/a.jar"] = JAR
    world.server.files["/cdn/b.jar"] = LIB
    return [mr_entry("mods/a.jar", JAR, f"{h}/cdn/a.jar"), mr_entry("mods/b.jar", LIB, f"{h}/cdn/b.jar", {"client": "optional", "server": "required"})]


def test_install_from_file_creates_instance_and_records(world, packs, tmp_path):
    files = site(world, tmp_path)
    src = build(tmp_path / "q.mrpack", index(files), [("overrides/config/q.toml", "k=1")])
    handle = packs.pick(src)["handle"]
    review = packs.review(handle)
    assert review["files"] == 1 and [o["path"] for o in review["optional"]] == ["mods/b.jar"] and review["overrides"]["files"] == 1
    inst, fn = packs.prepare_install(handle, {"name": "Quiet", "optional": ["mods/b.jar"]})
    run(fn)
    game = world.instances.game_dir(inst["id"])
    assert (game / "mods/a.jar").read_bytes() == JAR and (game / "mods/b.jar").read_bytes() == LIB and (game / "config/q.toml").read_text() == "k=1"
    rec = read_record(game)
    assert rec["name"] == "Quiet Pack" and set(rec["files"]) == {"mods/a.jar", "mods/b.jar"} and rec["overrides"]["config/q.toml"] == sha1(b"k=1")
    assert packs.info(inst["id"])["can_update"] is False
    with pytest.raises(Exception):
        packs.files.get(handle)   # the archive is dropped after install
    assert not any(world.paths.tmp_dir.glob("modpack-*"))


def test_failed_install_removes_the_new_instance(world, packs, tmp_path):
    files = site(world, tmp_path)
    files[0]["hashes"] = {"sha1": "0" * 40, "sha512": "0" * 128}   # wrong checksum
    handle = packs.pick(build(tmp_path / "bad.mrpack", index(files)))["handle"]
    inst, fn = packs.prepare_install(handle, {})
    with pytest.raises(Exception):
        run(fn)
    good, _broken = world.instances.list()
    assert all(i["id"] != inst["id"] for i in good)


def test_skipped_files_and_programs_need_confirmation(world, packs, tmp_path):
    bad = mr_entry("mods/a.jar", JAR, "https://evil.example/a.jar")
    packs.pack_host_ok = lambda fmt, u: "evil" not in u
    handle = packs.pick(build(tmp_path / "s.mrpack", index([bad]), [("overrides/run.bat", "x")]))["handle"]
    with pytest.raises(ValidationError) as e:
        packs.prepare_install(handle, {})
    assert e.value.details["needs"] == "accept_skipped"
    with pytest.raises(ValidationError) as e:
        packs.prepare_install(handle, {"accept_skipped": True})
    assert e.value.details["needs"] == "accept_programs"


def test_handles_are_validated(packs):
    for bad in ("../x", "", None, "g" * 16, "a" * 15):
        with pytest.raises(ValidationError):
            packs.files.get(bad)


# --- update planner ---
def item(path, body, pid="P", optional=False):
    return {"path": path, "source": "modrinth", "project_id": pid, "optional": optional, "title": path, "kind": "mod", "version_id": "v",
            "file": {"name": path.split("/")[-1], "url": "https://cdn.modrinth.com/x", "size": len(body), "sha1": sha1(body), "sha512": None}}


def test_plan_keeps_player_edits_and_removals(tmp_path):
    game = tmp_path / "g"
    (game / "mods").mkdir(parents=True)
    (game / "config").mkdir()
    (game / "mods/keep.jar").write_bytes(b"mine")        # player replaced it
    (game / "mods/old.jar").write_bytes(JAR)             # untouched, pack drops it
    (game / "mods/same.jar").write_bytes(JAR)
    (game / "config/c.toml").write_text("player")
    old = {"files": {"mods/keep.jar": {"sha1": sha1(JAR), "source": "modrinth", "project_id": "K"}, "mods/old.jar": {"sha1": sha1(JAR), "source": "modrinth", "project_id": "O"},
                     "mods/same.jar": {"sha1": sha1(JAR), "source": "modrinth", "project_id": "S"}, "mods/gone.jar": {"sha1": sha1(JAR), "source": "modrinth", "project_id": "G"}},
           "overrides": {"config/c.toml": sha1(b"pack1")}}
    items = [item("mods/keep.jar", NEWJAR, "K"), item("mods/same.jar", JAR, "S"), item("mods/gone.jar", NEWJAR, "G"), item("mods/new.jar", NEWJAR, "N")]
    plan = plan_update(old, items, [{"path": "config/c.toml", "sha1": sha1(b"pack2")}], game)
    assert [(i["path"], i["action"]) for i in plan["install"]] == [("mods/keep.jar", "replace"), ("mods/new.jar", "install")]
    assert plan["remove"] == ["mods/old.jar"] and plan["removed_by_player"] == 1 and plan["kept_overrides"] == 1 and plan["write"] == []


def test_plan_follows_renamed_files_of_the_same_project(tmp_path):
    game = tmp_path / "g"
    (game / "mods").mkdir(parents=True)
    (game / "mods/lib-1.jar").write_bytes(JAR)
    old = {"files": {"mods/lib-1.jar": {"sha1": sha1(JAR), "source": "modrinth", "project_id": "L"}}, "overrides": {}}
    plan = plan_update(old, [item("mods/lib-2.jar", NEWJAR, "L")], [], game)
    assert plan["install"][0]["replaces"] == "mods/lib-1.jar" and plan["remove"] == []


# --- update + undo through the fake sites ---
def test_update_changes_files_and_undo_restores(world, packs, tmp_path):
    h = world.server.base
    files = site(world, tmp_path)
    world.server.files["/cdn/a2.jar"] = NEWJAR
    v1 = pack_bytes(tmp_path, files[:1], [("overrides/config/q.toml", "k=1")], "v1")
    v2 = pack_bytes(tmp_path, [mr_entry("mods/a.jar", NEWJAR, f"{h}/cdn/a2.jar"), files[1]], [("overrides/config/q.toml", "k=2")], "v2")
    world.server.files.update({"/cdn/pack1.mrpack": v1, "/cdn/pack2.mrpack": v2,
                               "/v2/version/v1": j(mver("v1", "PACK", "1.0", body=v1, filename="pack1.mrpack", host=h)),
                               "/v2/version/v2": j(mver("v2", "PACK", "2.0", body=v2, filename="pack2.mrpack", host=h))})
    handle, fetch = packs.fetch("modrinth", "PACK", "v1")
    run(fetch)
    inst, fn = packs.prepare_install(handle, {"name": "Q"})
    run(fn)
    game = world.instances.game_dir(inst["id"])
    assert packs.info(inst["id"])["can_update"] and (game / "mods/a.jar").read_bytes() == JAR
    (game / "config/q.toml").write_text("k=1")
    updates = ModpackUpdates(packs)
    out = run(lambda t: updates.update(inst["id"], "v2", t), )
    assert (game / "mods/a.jar").read_bytes() == NEWJAR and (game / "config/q.toml").read_text() == "k=2" and (game / "mods/b.jar").exists() is False
    assert read_record(game)["version_id"] == "v2"
    change = world.content.snapshots.list(inst["id"])[0]
    world.content.snapshots.undo(inst["id"], change["id"])
    assert (game / "mods/a.jar").read_bytes() == JAR and (game / "config/q.toml").read_text() == "k=1"
    assert out["changed"] == 1 and read_record(game)["version_id"] == "v1"


# --- export ---
def exporter(world):
    return Exporter(world.paths, world.instances, world.content.store, world.content.clients["modrinth"], lambda i: i in world.active)


def test_export_mrpack_lists_known_files_and_filters_secrets(world):
    from contentfx import publish_alpha, run_install
    publish_alpha(world)
    run_install(world)
    game = world.instances.game_dir(world.instance["id"])
    (game / "mods/hand.jar").write_bytes(b"PK mine")
    (game / "config").mkdir()
    (game / "config/a.toml").write_text("x=1")
    (game / "config/api_token.txt").write_text("secret")
    (game / "saves").mkdir()
    (game / "saves/level.dat").write_text("world")
    h = world.server.base
    known = {sha1(JAR): {"project_id": "AAA", "id": "a2", "files": [{"hashes": {"sha1": sha1(JAR), "sha512": s512(JAR)}, "url": f"{h}/cdn/AAA-2.0.jar", "filename": "AAA-2.0.jar", "size": len(JAR)}]}}
    world.server.posts["/v2/version_files"] = lambda body: {k: v for k, v in known.items() if k in body["hashes"]}
    ex, opts = exporter(world), {"format": "mrpack", "name": "My Pack", "version": "1.0"}
    prev = ex.preview(world.instance["id"], opts)
    assert prev["listed"] == 1 and prev["left_out_count"] >= 2 and prev["config_files"] == 1
    out = ex.write(world.instance["id"], opts, Task("t", EventBus()))
    zf = zipfile.ZipFile(world.paths.exports_dir / out["file"])
    names = set(zf.namelist())
    idx = json.loads(zf.read("modrinth.index.json"))
    assert [f["path"] for f in idx["files"]] == ["mods/AAA-2.0.jar"] and idx["dependencies"] == {"minecraft": "1.21.1", "fabric-loader": "0.16.9"}
    assert "overrides/config/a.toml" in names and not any("token" in n or "saves" in n or "hand.jar" in n for n in names)
    again = ex.write(world.instance["id"], {**opts, "include_other": True}, Task("t", EventBus()))
    assert "overrides/mods/hand.jar" in zipfile.ZipFile(world.paths.exports_dir / again["file"]).namelist() and again["file"] != out["file"]
    assert read_pack(world.paths.exports_dir / out["file"])["name"] == "My Pack"


def test_export_refuses_a_running_instance_and_bad_format(world):
    ex = exporter(world)
    world.active.add(world.instance["id"])
    with pytest.raises(ValidationError):
        ex.write(world.instance["id"], {"format": "mrpack"}, Task("t", EventBus()))
    with pytest.raises(ValidationError):
        ex.preview(world.instance["id"], {"format": "exe"})
