"""Plans, installs, CurseForge flows and the bridge, against a local fake Modrinth/CurseForge."""
import threading

import pytest

from contentfx import (JAR, LIB, cf_file, cf_mod, j, modrinth_hit, mver, publish_alpha, run_install, search, sha1,  # noqa: F401
                       world)
from vortexmc.api import Api
from vortexmc.core.errors import NetworkError, NotConfiguredError, ValidationError
from vortexmc.services.apicache import ApiCache
from vortexmc.services.content import Content
from vortexmc.services.modrinth import Modrinth


def test_plan_picks_newest_release_and_resolves_required_dependencies(world):
    publish_alpha(world)
    plan = world.content.plan(world.instance["id"], "modrinth", "AAA", "mod")
    assert plan["ok"] and plan["problems"] == []
    assert [(i["role"], i["project_id"], i["version"], i["action"]) for i in plan["items"]] == [
        ("main", "AAA", "2.0", "install"), ("dependency", "BBB", "1.0", "install")]
    assert [i["title"] for i in plan["items"]] == ["Alpha", "Beta Lib"] and plan["bytes"] == len(JAR) + len(LIB)


def test_install_downloads_verifies_records_and_cleans_up(world):
    publish_alpha(world)
    plan = run_install(world)
    game = world.instances.game_dir(world.instance["id"])
    assert (game / "mods" / "AAA-2.0.jar").read_bytes() == JAR and (game / "mods" / "BBB-1.0.jar").read_bytes() == LIB
    rows = {r["project_id"]: r for r in world.content.store.listing(world.instance["id"])}
    assert rows["AAA"]["role"] == "main" and rows["BBB"]["role"] == "dependency" and rows["AAA"]["sha1"] == sha1(JAR)
    assert rows["AAA"]["present"] and rows["AAA"]["loader"] == "fabric" and rows["AAA"]["mc_version"] == "1.21.1"
    assert not any(world.paths.tmp_dir.glob("content-*"))
    again = world.content.plan(world.instance["id"], "modrinth", "AAA", "mod")
    assert [i["action"] for i in again["items"]] == ["skip", "skip"]
    assert plan["ok"]


def test_installing_another_version_replaces_the_old_file_but_leaves_dependencies(world):
    publish_alpha(world)
    run_install(world)
    game = world.instances.game_dir(world.instance["id"])
    old = mver("a1", "AAA", "1.0", body=JAR[:777], host=world.server.base, deps=[("BBB",)])
    world.server.files["/v2/version/a1"] = j(old)
    world.server.files["/cdn/AAA-1.0.jar"] = JAR[:777]
    plan = world.content.plan(world.instance["id"], "modrinth", "AAA", "mod", "a1")
    assert [(i["version_id"], i["action"], i["replaces"]) for i in plan["items"]][0] == ("a1", "replace", "mods/AAA-2.0.jar")
    assert plan["problems"] == [] and plan["items"][1]["action"] == "skip"  # dependency already there: left alone
    run_install(world, version_id="a1")
    assert (game / "mods" / "AAA-1.0.jar").is_file() and not (game / "mods" / "AAA-2.0.jar").exists()
    assert (game / "mods" / "BBB-1.0.jar").is_file()
    assert [r["version"] for r in world.content.store.listing(world.instance["id"]) if r["project_id"] == "AAA"] == ["1.0"]


def test_an_unknown_version_id_is_a_blocking_problem(world):
    publish_alpha(world)
    plan = world.content.plan(world.instance["id"], "modrinth", "AAA", "mod", "nope")
    assert not plan["ok"] and plan["problems"][0]["code"] == "no_version"


def test_a_failed_download_installs_nothing(world):
    publish_alpha(world)
    world.server.files["/cdn/BBB-1.0.jar"] = b"tampered bytes"  # hash and size no longer match
    with pytest.raises(NetworkError):
        run_install(world)
    game = world.instances.game_dir(world.instance["id"])
    assert not (game / "mods").exists() or list((game / "mods").iterdir()) == []
    assert world.content.store.listing(world.instance["id"]) == [] and not any(world.paths.tmp_dir.glob("content-*"))


def test_missing_dependency_build_is_a_warning_that_needs_force(world):
    publish_alpha(world, deps=(("CCC",),))
    world.server.files["/v2/project/CCC/version"] = j([mver("c1", "CCC", "1.0", mc=("1.19",), host=world.server.base)])
    plan = world.content.plan(world.instance["id"], "modrinth", "AAA", "mod")
    assert plan["ok"] and [p["code"] for p in plan["problems"]] == ["no_version"] and plan["problems"][0]["level"] == "warning"
    with pytest.raises(ValidationError) as e:
        run_install(world)
    assert e.value.details["problems"][0]["code"] == "no_version"
    run_install(world, force=True)
    assert (world.instances.game_dir(world.instance["id"]) / "mods" / "AAA-2.0.jar").is_file()


def test_no_compatible_build_for_the_main_project_blocks(world):
    world.server.files["/v2/project/AAA/version"] = j([mver("a1", "AAA", "1.0", mc=("1.19",), host=world.server.base)])
    plan = world.content.plan(world.instance["id"], "modrinth", "AAA", "mod")
    assert not plan["ok"] and plan["problems"][0]["level"] == "blocking" and "Minecraft 1.21.1 on Fabric" in plan["problems"][0]["message"]
    with pytest.raises(ValidationError):
        run_install(world, force=True)  # force never overrides a blocking problem


def test_optional_embedded_and_cyclic_dependencies_are_handled(world):
    h = world.server.base
    world.server.files["/v2/project/AAA/version"] = j([mver("a2", "AAA", "2.0", host=h, deps=[("OPT", None, "optional"), ("EMB", None, "embedded"), ("BBB",)])])
    world.server.files["/v2/project/BBB/version"] = j([mver("b1", "BBB", "1.0", body=LIB, host=h, deps=[("AAA",)])])  # cycle
    plan = world.content.plan(world.instance["id"], "modrinth", "AAA", "mod")
    assert [i["project_id"] for i in plan["items"]] == ["AAA", "BBB"]


def pinned(world, pin_mc):
    h = world.server.base
    world.server.files["/v2/project/AAA/version"] = j([mver("a2", "AAA", "2.0", host=h, deps=[("BBB", "b-pin")])])
    world.server.files["/v2/version/b-pin"] = j(mver("b-pin", "BBB", "0.9", mc=pin_mc, body=LIB, host=h, filename="BBB-0.9.jar"))
    world.server.files["/v2/project/BBB/version"] = j([mver("b1", "BBB", "1.0", body=LIB, host=h)])
    return world.content.plan(world.instance["id"], "modrinth", "AAA", "mod")["items"][1]["version_id"]


def test_a_pinned_dependency_version_is_used(world):
    assert pinned(world, ("1.21.1",)) == "b-pin"


def test_a_pin_for_another_minecraft_version_falls_back_to_a_fitting_build(world):
    assert pinned(world, ("1.19",)) == "b1"


def test_explicit_version_outside_the_instance_needs_confirmation(world):
    world.server.files["/v2/version/old"] = j(mver("old", "AAA", "0.1", mc=("1.19",), host=world.server.base))
    plan = world.content.plan(world.instance["id"], "modrinth", "AAA", "mod", "old")
    assert plan["ok"] and plan["problems"][0]["code"] == "incompatible_version"
    world.server.files["/v2/version/other"] = j(mver("other", "ZZZ", "1", host=world.server.base))
    with pytest.raises(ValidationError, match="another project"):
        world.content.plan(world.instance["id"], "modrinth", "AAA", "mod", "other")


def test_existing_untracked_file_and_unsafe_names(world):
    publish_alpha(world, deps=())
    game = world.instances.game_dir(world.instance["id"])
    (game / "mods").mkdir()
    (game / "mods" / "AAA-2.0.jar").write_bytes(b"mine")
    plan = world.content.plan(world.instance["id"], "modrinth", "AAA", "mod")
    assert [p["code"] for p in plan["problems"]] == ["overwrite"]
    with pytest.raises(ValidationError):
        run_install(world)
    run_install(world, force=True)
    assert (game / "mods" / "AAA-2.0.jar").read_bytes() == JAR
    world.server.files["/v2/project/EVIL/version"] = j([mver("e1", "EVIL", "1", host=world.server.base, filename="../../evil.jar")])
    plan = world.content.plan(world.instance["id"], "modrinth", "EVIL", "mod")
    assert not plan["ok"] and plan["problems"][0]["code"] == "bad_file" and not (game.parent / "evil.jar").exists()


def test_untrusted_download_host_is_refused(world):
    publish_alpha(world, deps=())
    strict = Content(world.paths, world.content.dl, world.instances, lambda i: False, lambda: "k",
                     modrinth=world.content.clients["modrinth"], curseforge=world.content.clients["curseforge"])
    plan = strict.plan(world.instance["id"], "modrinth", "AAA", "mod")  # fake server is http://127.0.0.1
    assert not plan["ok"] and "trusted download sites" in plan["problems"][0]["message"]


def test_resource_packs_shaders_and_datapacks_go_to_the_right_folders(world):
    h = world.server.base
    for pid, kind, folder in (("RP", "resourcepack", "resourcepacks"), ("SH", "shader", "shaderpacks")):
        world.server.files[f"/v2/project/{pid}/version"] = j([mver(f"{pid}1", pid, "1", loaders=("minecraft",), host=h, filename=f"{pid}.zip")])
        world.server.files[f"/cdn/{pid}.zip"] = JAR
        run_install(world, pid=pid, kind=kind)
        assert (world.instances.game_dir(world.instance["id"]) / folder / f"{pid}.zip").is_file()
    world.server.files["/v2/project/DP/version"] = j([mver("dp1", "DP", "1", loaders=("datapack",), host=h, filename="dp.zip")])
    world.server.files["/cdn/dp.zip"] = JAR
    with pytest.raises(ValidationError, match="world"):
        run_install(world, pid="DP", kind="datapack")
    save = world.instances.game_dir(world.instance["id"]) / "saves" / "My World"
    save.mkdir(parents=True)
    (save / "level.dat").write_bytes(b"x")
    assert world.content.store.worlds(world.instance["id"]) == ["My World"]
    with pytest.raises(ValidationError, match="world"):
        run_install(world, pid="DP", kind="datapack", world="../escape")
    run_install(world, pid="DP", kind="datapack", world="My World")
    assert (save / "datapacks" / "dp.zip").is_file()


def test_instance_rules(world):
    publish_alpha(world, deps=())
    vanilla = world.instances.create("Plain", "1.21.1")
    horizon = world.instances.create("Hz", "26.3", kind="horizon")
    with pytest.raises(ValidationError, match="mod loader"):
        run_install(world, instance=vanilla)
    with pytest.raises(ValidationError, match="Horizon"):
        run_install(world, instance=horizon)
    with pytest.raises(ValidationError, match="Horizon"):
        world.content.plan(horizon["id"], "modrinth", "AAA", "resourcepack")
    with pytest.raises(ValidationError, match="Modpack|modpack"):
        world.content.plan(world.instance["id"], "modrinth", "AAA", "modpack")
    world.active.add(world.instance["id"])
    with pytest.raises(ValidationError, match="Stop the game"):
        run_install(world)
    with pytest.raises(ValidationError):
        world.content.plan(world.instance["id"], "bogus", "AAA", "mod")


def test_curseforge_plan_install_and_dependency_types(world):
    h, s = world.server.base, world.server
    s.files["/v1/mods/7/files"] = j({"data": [cf_file(70, 7, "alpha-cf", deps=[(8, 3), (9, 2), (10, 5)], host=h),
                                              cf_file(71, 7, "alpha-beta", rel=2, date="2026-04-01T00:00:00Z", host=h)]})
    s.files["/v1/mods/8/files"] = j({"data": [cf_file(80, 8, "lib-cf", body=LIB, host=h)]})
    s.files["/v1/mods/7"] = j({"data": {"id": 7, "name": "Alpha CF"}})
    s.files["/v1/mods/8"] = j({"data": {"id": 8, "name": "Lib CF"}})
    s.files["/cdn/alpha-cf.jar"] = JAR
    s.files["/cdn/lib-cf.jar"] = LIB
    plan = world.content.plan(world.instance["id"], "curseforge", "7", "mod")
    assert [(i["title"], i["version_id"]) for i in plan["items"]] == [("Alpha CF", "70"), ("Lib CF", "80")]
    run_install(world, source="curseforge", pid="7")
    rows = world.content.store.listing(world.instance["id"])
    assert {r["source"] for r in rows} == {"curseforge"} and {r["project_id"] for r in rows} == {"7", "8"}
    assert any(q.startswith("/v1/mods/7/files") and "modLoaderType=4" in q and "gameVersion=1.21.1" in q for q, _ in s.seen)
    assert all(hd.get("x-api-key") == "secret-key" for q, hd in s.seen if q.startswith("/v1/"))


def test_curseforge_files_without_a_download_url_are_manual_only(world):
    world.server.files["/v1/mods/7/files"] = j({"data": [cf_file(70, 7, "locked", url=None)]})
    world.server.files["/v1/mods/7"] = j({"data": {"id": 7, "name": "Locked"}})
    plan = world.content.plan(world.instance["id"], "curseforge", "7", "mod")
    assert not plan["ok"] and plan["problems"][0]["code"] == "manual_download" and "CurseForge page" in plan["problems"][0]["message"]
    with pytest.raises(ValidationError):
        run_install(world, source="curseforge", pid="7", force=True)
    assert not any("forgecdn" in q or "edge." in q for q, _ in world.server.seen)  # never guesses a CDN link


def test_curseforge_without_a_key_is_a_clear_error(world):
    world.cf_key["value"] = ""
    with pytest.raises(NotConfiguredError):
        world.content.versions("curseforge", "7", "mod", "1.21.1", "fabric", False)


def test_curseforge_bad_ids_never_reach_the_network(world):
    for bad in ("abc", "7/../8", "7?x=1"):
        with pytest.raises(ValidationError):
            world.content.versions("curseforge", bad, "mod", "", "", False)
    assert world.server.seen == []


def test_categories_merge_sources(world):
    world.server.files["/v2/tag/category"] = j([{"name": "adventure", "project_type": "mod"}, {"name": "fabric", "project_type": "mod"},
                                                 {"name": "decoration", "project_type": "resourcepack"}])
    world.server.files["/v1/categories"] = j({"data": [{"id": 5, "slug": "adventure", "name": "Adventure"}, {"id": 6, "slug": "tech", "name": "Tech"},
                                                        {"id": 1, "slug": "mods", "name": "Mods", "isClass": True}]})
    cats = world.content.categories("mod")
    assert [(c["slug"], c["sources"]) for c in cats] == [("adventure", ["modrinth", "curseforge"]), ("tech", ["curseforge"])]
    world.server.files["/v2/search"] = j({"hits": [modrinth_hit()], "total_hits": 1})
    world.server.files["/v1/mods/search"] = j({"data": [cf_mod()], "pagination": {"totalCount": 1}})
    res = search(world, category="tech")
    assert [h["source"] for h in res["hits"]] == ["curseforge"] and res["errors"][0]["code"] == "skipped"


def test_bridge_validates_and_installs_as_a_task(ctx, server, tmp_path):
    api = Api(ctx)
    game = api._game
    cache = ApiCache(ctx.paths.db_file)
    game.content = Content(ctx.paths, game.downloader, game.instances, game.launcher.is_active, lambda: None,
                           modrinth=Modrinth(cache, server.base + "/v2"), host_ok=lambda u: True)
    inst = game.instances.create("Bridge", "1.21.1", loader="fabric", loader_version="0.16.9")
    for bad in ({"kind": "nope"}, {"sources": ["x"]}, {"loader": "rift"}, {"sort": "random"}, {"category": "../x"}, {"page": -1}, {"mc_version": "1 2"}, {"query": "x" * 101}):
        res = api.search_content(bad)
        assert res["ok"] is False and res["error"]["code"] == "validation", bad
    assert api.search_content("text")["ok"] is False
    assert api.open_content_page("https://example.com/x")["ok"] is False
    assert api.plan_content_install(inst["id"], "modrinth", "../x", "mod")["ok"] is False
    assert api.list_installed_content(inst["id"]) == {"ok": True, "data": []}
    assert api.list_instance_worlds(inst["id"]) == {"ok": True, "data": []}
    server.files["/v2/project/AAA/version"] = j([mver("a2", "AAA", "2.0", host=server.base)])
    server.files["/v2/projects"] = j([{"id": "AAA", "title": "Alpha"}])
    server.files["/cdn/AAA-2.0.jar"] = JAR
    started = api.install_content(inst["id"], "modrinth", "AAA", "mod")
    assert started["ok"] and started["data"]["name"] == "Adding to Bridge"
    done = threading.Event()
    task = ctx.tasks.get(started["data"]["id"])
    for _ in range(200):
        if task.finished:
            break
        done.wait(0.05)
    assert task.state == "done", task.error
    assert [r["title"] for r in api.list_installed_content(inst["id"])["data"]] == ["Alpha"]
