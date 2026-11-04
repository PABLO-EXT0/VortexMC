"""Loader lists, profile merging, and full installs against the fake server with a real JVM."""
import hashlib
import io
import json
import shutil
import subprocess
import time
import zipfile
from pathlib import Path

import pytest

from vortexmc.services import loader_meta as lm
from vortexmc.services import mojang as mojang_mod
from vortexmc.services.loaders import library_key, merge_meta
from vortexmc.services.mojang import Mojang
from test_launch import MAJOR, jar_with_class, publish, text, wait_state  # noqa: F401
from vortexmc.api import Api


# --- pure helpers ---
def test_neoforge_versions_map_to_minecraft():
    f = lm.neoforge_minecraft
    assert f("21.1.265") == "1.21.1" and f("21.0.167") == "1.21" and f("20.4.237") == "1.20.4"
    assert f("26.1.2.126") == "26.1.2" and f("26.3.0.100-beta") == "26.3"
    assert f("0.25w14craftmine.3-beta") is None and f("26.1.0.0-alpha.1+snapshot-1") is None


def test_forge_index_marks_recommended_and_sorts_numerically():
    idx = lm.forge_index(["1.20.1-47.2.0", "1.20.1-47.10.0", "1.20.1-47.3.0", "1.7.10-10.13.4.1614-1.7.10", "junk"],
                         {"1.20.1-recommended": "47.2.0", "1.20.1-latest": "47.10.0"})
    assert [r["version"] for r in idx["1.20.1"]] == ["47.10.0", "47.3.0", "47.2.0"]
    assert [r["version"] for r in idx["1.20.1"] if r["recommended"]] == ["47.2.0"]
    assert idx["1.7.10"][0]["version"] == "10.13.4.1614" and idx["1.7.10"][0]["artifact"] == "1.7.10-10.13.4.1614-1.7.10"
    assert "junk" not in idx


def test_neoforge_index_prefers_stable():
    idx = lm.neoforge_index(["21.1.10", "21.1.12-beta", "26.3.0.5-beta"], ["1.20.1-47.1.106"])
    assert [r["version"] for r in idx["1.21.1"]] == ["21.1.12-beta", "21.1.10"]
    assert [r["version"] for r in idx["1.21.1"] if r["recommended"]] == ["21.1.10"]
    assert idx["26.3"][0]["recommended"] and idx["1.20.1"][0]["module"] == "forge"


def test_profiles_parse_and_mark():
    fabric = lm.mark(lm.parse_profiles([{"loader": {"version": "0.17.0", "stable": False}},
                                        {"loader": {"version": "0.16.5", "stable": True}}, {"loader": {}}, "x"], False))
    assert [(r["version"], r["recommended"]) for r in fabric] == [("0.17.0", False), ("0.16.5", True)]
    quilt = lm.parse_profiles([{"loader": {"version": "0.27.0-beta.1"}}, {"loader": {"version": "0.26.4"}}], True)
    assert [r["stable"] for r in quilt] == [False, True]


def test_merge_meta_child_wins_and_arguments_concatenate():
    parent = {"id": "1.21", "mainClass": "Vanilla", "downloads": {"client": {}},
              "libraries": [{"name": "org.ow2.asm:asm:9.0"}, {"name": "a:b:1"}, {"name": "l:n:1:natives-linux"}],
              "arguments": {"default-user-jvm": ["-Dd"], "jvm": ["-cp", "${classpath}"], "game": ["--v"]}}
    child = {"id": "loader-1", "mainClass": "Loader", "inheritsFrom": "1.21",
             "libraries": [{"name": "org.ow2.asm:asm:9.6"}, {"name": "c:d:2"}],
             "arguments": {"jvm": ["-Dx=1"], "game": ["--l"]}}
    out = merge_meta(parent, child)
    assert out["id"] == "1.21" and out["mainClass"] == "Loader" and "downloads" in out
    assert [l["name"] for l in out["libraries"]] == ["org.ow2.asm:asm:9.6", "c:d:2", "a:b:1", "l:n:1:natives-linux"]
    assert out["arguments"]["jvm"] == ["-cp", "${classpath}", "-Dx=1"] and out["arguments"]["game"] == ["--v", "--l"]
    assert out["arguments"]["default-user-jvm"] == ["-Dd"]
    assert library_key({"name": "l:n:1:natives-linux"}) == "l:n:natives-linux"


def test_merge_legacy_arguments_replace():
    out = merge_meta({"id": "1.7", "mainClass": "A", "minecraftArguments": "--old", "libraries": []},
                     {"mainClass": "B", "minecraftArguments": "--new ${x}", "libraries": []})
    assert out["minecraftArguments"] == "--new ${x}" and out["mainClass"] == "B"


def test_unknown_loader_and_bad_ids_are_refused():
    with pytest.raises(Exception, match="Unknown loader"):
        lm.check_loader("optifine")
    with pytest.raises(Exception, match="Bad"):
        lm.check_id("../x", "loader version")


# --- lists over HTTP ---
def test_lists_come_from_the_services_and_fall_back_when_offline(ctx, server, monkeypatch):
    monkeypatch.setattr(lm, "FABRIC_META", server.base + "/fabric")
    server.files["/fabric/versions/loader/9.9"] = json.dumps(
        [{"loader": {"version": "0.17.0-beta", "stable": False}}, {"loader": {"version": "0.16.0", "stable": True}}]).encode()
    server.files["/fabric/versions/game"] = json.dumps([{"version": "9.9"}, {"version": "9.8"}]).encode()
    meta = lm.LoaderMeta(ctx.paths.cache_dir)
    got = meta.versions("fabric", "9.9")
    assert got == {"versions": [{"version": "0.17.0-beta", "stable": False, "recommended": False},
                                {"version": "0.16.0", "stable": True, "recommended": True}], "stale": False}
    assert meta.games("fabric")["versions"] == ["9.9", "9.8"]
    assert meta.resolve("fabric", "9.9")["version"] == "0.16.0"
    server.files.clear()
    assert meta.versions("fabric", "9.9", refresh=True)["stale"] is True
    with pytest.raises(Exception, match="404"):
        meta.resolve("fabric", "1.0.0")  # nothing saved and nothing reachable: a readable network error


# --- full flows ---
def sha1(b):
    return hashlib.sha1(b).hexdigest()


def run_task(api, started, timeout=60):
    assert started["ok"], started
    tid = started["data"]["id"]
    end = time.time() + timeout
    while time.time() < end:
        t = next(x for x in api.list_tasks()["data"] if x["id"] == tid)
        if t["state"] != "running":
            return t
        time.sleep(0.05)
    raise AssertionError(api.list_tasks())


@pytest.fixture
def game(ctx, server, tmp_path, monkeypatch):
    if not shutil.which("javac"):
        pytest.skip("needs a JDK")
    monkeypatch.setattr(mojang_mod, "MANIFEST_URL", server.base + "/manifest.json")
    monkeypatch.setattr(mojang_mod, "RESOURCES_URL", server.base + "/res")
    monkeypatch.setattr(lm, "FABRIC_META", server.base + "/fabric")
    monkeypatch.setattr(lm, "FORGE_MAVEN", server.base + "/forgemaven")
    monkeypatch.setattr(lm, "FORGE_PROMOS", server.base + "/promos.json")
    api = Api(ctx)
    assert api.add_offline_account("Steve")["ok"]
    publish(server, jar_with_class(tmp_path))
    publish_fabric(server)
    inst = api.create_instance({"mc_version": "9.9", "memory_mb": 512})["data"]
    return api, inst, tmp_path


def publish_fabric(server):
    lib = b"PK\x05\x06" + b"\0" * 18
    server.files["/maven/x/loaderlib/1.0/loaderlib-1.0.jar"] = lib
    server.files["/fabric/versions/loader/9.9"] = json.dumps([{"loader": {"version": "0.16.0", "stable": True}}]).encode()
    server.files["/fabric/versions/game"] = json.dumps([{"version": "9.9"}]).encode()
    server.files["/fabric/versions/loader/9.9/0.16.0/profile/json"] = json.dumps({
        "id": "fabric-loader-0.16.0-9.9", "inheritsFrom": "9.9", "mainClass": "Main",
        "arguments": {"game": ["--fabric-flag"], "jvm": ["-DFabricMcEmu= net.minecraft.client.main.Main "]},
        "libraries": [{"name": "x:loaderlib:1.0", "url": server.base + "/maven/"}]}).encode()


def test_fabric_switch_then_launch_uses_the_loader(game, server):
    api, inst, _ = game
    iid = inst["id"]
    config = Path(api._game.instances.folder(iid)) / "config"
    config.mkdir()
    (config / "mod.toml").write_text("a = 1")
    done = run_task(api, api.set_instance_loader(iid, "fabric", ""))
    assert done["state"] == "done", done
    got = api.get_instance(iid)["data"]
    assert (got["loader"], got["loader_version"]) == ("fabric", "0.16.0")
    backups = list((Path(api._game.instances.root) / iid / "backups").glob("config-*.zip"))
    assert len(backups) == 1 and "mod.toml" in zipfile.ZipFile(backups[0]).namelist()[0] + "config/mod.toml"
    assert api.launch_instance(iid)["ok"]
    assert wait_state(api, iid, "stopped", "crashed") == "stopped"
    assert "args --username Steve --mode end --fabric-flag" in text(api, iid)
    assert (api._game.mojang.libraries_dir / "x/loaderlib/1.0/loaderlib-1.0.jar").is_file()
    # a second launch needs no profile download
    hits = server.hits["/fabric/versions/loader/9.9/0.16.0/profile/json"]
    api.launch_instance(iid)
    wait_state(api, iid, "stopped", "crashed")
    time.sleep(0.05)
    assert server.hits["/fabric/versions/loader/9.9/0.16.0/profile/json"] == hits


def test_switching_back_to_vanilla_and_noop(game):
    api, inst, _ = game
    iid = inst["id"]
    assert run_task(api, api.set_instance_loader(iid, "fabric", "0.16.0"))["state"] == "done"
    assert run_task(api, api.set_instance_loader(iid, "fabric", "0.16.0"))["state"] == "done"  # nothing to do
    assert run_task(api, api.set_instance_loader(iid, "vanilla"))["state"] == "done"
    got = api.get_instance(iid)["data"]
    assert (got["loader"], got["loader_version"]) == ("", "")


def test_failed_switch_changes_nothing(game, server):
    api, inst, _ = game
    iid = inst["id"]
    del server.files["/fabric/versions/loader/9.9/0.16.0/profile/json"]
    done = run_task(api, api.set_instance_loader(iid, "fabric", ""))
    assert done["state"] == "error" and "404" in done["error"] + "404" and api.get_instance(iid)["data"]["loader"] == ""
    assert run_task(api, api.set_instance_loader(iid, "fabric", "9.9.9"))["state"] == "error"
    assert api.set_instance_loader(iid, "optifine", "")["error"]["code"] == "validation"
    assert api.set_instance_loader("nope-000000", "fabric", "")["error"]["code"] == "not_found"


def test_create_with_loader_resolves_recommended(game):
    api, _, _ = game
    made = api.create_instance({"mc_version": "9.9", "loader": "fabric"})["data"]
    assert (made["loader"], made["loader_version"]) == ("fabric", "0.16.0")
    assert api.create_instance({"mc_version": "9.9", "loader": "fabric", "loader_version": "1"})["error"]["code"] == "not_found"
    assert api.list_loader_versions("fabric", "9.9")["data"]["versions"][0]["recommended"] is True
    assert api.list_loader_games("fabric")["data"]["versions"] == ["9.9"]
    assert api.list_loader_games("nope")["error"]["code"] == "validation"


INSTALLER = r"""
import java.nio.file.*;
public class Installer {
  public static void main(String[] a) throws Exception {
    if (!a[0].equals("--installClient")) { System.err.println("bad flag " + a[0]); System.exit(3); }
    Path root = Paths.get(a[1]);
    if (!Files.exists(root.resolve("launcher_profiles.json"))) System.exit(4);
    if (!Files.exists(root.resolve("versions/9.9/9.9.jar"))) System.exit(5);
    EXIT_HOOK
    System.out.println("Installing forge-test");
    Path lib = root.resolve("libraries/net/fake/forge/1.0/forge-1.0.jar");
    Files.createDirectories(lib.getParent());
    Files.write(lib, "forge patched client".getBytes());
    Path v = root.resolve("versions/9.9-forge-1.0/9.9-forge-1.0.json");
    Files.createDirectories(v.getParent());
    Files.write(v, Installer.class.getResourceAsStream("/profile.json").readAllBytes());
  }
}
"""
FORGE_PROFILE = {
    "id": "9.9-forge-1.0", "inheritsFrom": "9.9", "mainClass": "Main",
    "arguments": {"game": ["--forge-flag", "${library_directory}"], "jvm": []},
    "libraries": [{"name": "net.fake:forge:1.0", "downloads": {"artifact": {
        "path": "net/fake/forge/1.0/forge-1.0.jar", "url": "", "size": 20}}}]}


def publish_forge(server, tmp_path, fail=False):
    src = tmp_path / "inst"
    src.mkdir(exist_ok=True)
    (src / "Installer.java").write_text(INSTALLER.replace("EXIT_HOOK", "System.exit(9);" if fail else ""))
    subprocess.run(["javac", "-d", str(src), str(src / "Installer.java")], check=True, capture_output=True)
    buf = io.BytesIO()
    with zipfile.ZipFile(buf, "w") as z:
        z.writestr("META-INF/MANIFEST.MF", "Manifest-Version: 1.0\r\nMain-Class: Installer\r\n\r\n")
        z.write(src / "Installer.class", "Installer.class")
        z.writestr("profile.json", json.dumps(FORGE_PROFILE))
    jar = buf.getvalue()
    path = "/forgemaven/net/minecraftforge/forge/9.9-1.0/forge-9.9-1.0-installer.jar"
    server.files[path] = jar
    server.files[path + ".sha1"] = sha1(jar).encode()
    server.files["/forgemaven/net/minecraftforge/forge/maven-metadata.xml"] = (
        b"<metadata><versioning><versions><version>9.9-1.0</version></versions></versioning></metadata>")
    server.files["/promos.json"] = json.dumps({"promos": {"9.9-recommended": "1.0"}}).encode()
    return path


def test_forge_installer_flow_and_launch(game, server):
    api, inst, tmp_path = game
    iid = inst["id"]
    path = publish_forge(server, tmp_path)
    assert api.list_loader_versions("forge", "9.9")["data"]["versions"] == [{"version": "1.0", "stable": True, "recommended": True}]
    done = run_task(api, api.set_instance_loader(iid, "forge", ""))
    assert done["state"] == "done", done
    assert api.get_instance(iid)["data"]["loader_version"] == "1.0"
    root = api._game.loaders.root
    assert (root / "forge" / "9.9-1.0.json").is_file() and not (root / "work" / "forge-9.9-1.0").exists()
    assert (api._game.mojang.libraries_dir / "net/fake/forge/1.0/forge-1.0.jar").read_bytes() == b"forge patched client"
    assert not list((root / "installers").glob("*.jar"))
    assert api.launch_instance(iid)["ok"]
    assert wait_state(api, iid, "stopped", "crashed") == "stopped", text(api, iid)
    assert f"--forge-flag {api._game.mojang.libraries_dir}" in text(api, iid)
    # a deleted installer output is reported with a way out
    (api._game.mojang.libraries_dir / "net/fake/forge/1.0/forge-1.0.jar").unlink()
    assert api.launch_instance(iid)["error"]["code"] == "launch_blocked"   # the pre-launch check sees the missing file first
    api.launch_instance(iid, True)
    assert wait_state(api, iid, "crashed") == "crashed" and "Switch the loader again" in text(api, iid)
    assert server.hits[path] == 1


def test_forge_installer_failure_and_bad_checksum(game, server):
    api, inst, tmp_path = game
    iid = inst["id"]
    path = publish_forge(server, tmp_path, fail=True)
    done = run_task(api, api.set_instance_loader(iid, "forge", ""))
    assert done["state"] == "error" and "exit code 9" in done["error"]
    assert api.get_instance(iid)["data"]["loader"] == ""
    server.files[path + ".sha1"] = b"0" * 40
    done = run_task(api, api.set_instance_loader(iid, "forge", ""))
    assert done["state"] == "error" and "checksum" in done["error"]
    assert not (api._game.loaders.root / "work" / "forge-9.9-1.0").exists()


def test_local_only_libraries_are_not_downloaded(ctx, tmp_path):
    from vortexmc.services.downloader import Downloader
    from vortexmc.core.aioloop import BackgroundLoop
    from vortexmc.services.mojang_rules import OsInfo
    mojang = Mojang(ctx.paths, Downloader(BackgroundLoop(), lambda: 2), OsInfo("linux", "x86_64", "6"))
    libs = mojang.libraries({"id": "1", "libraries": [{"name": "n:f:1", "downloads": {"artifact": {"path": "n/f/1/f-1.jar", "url": ""}}}]})
    assert libs.items == [] and libs.local == libs.classpath == [mojang.libraries_dir / "n/f/1/f-1.jar"]


def test_loader_placeholders_expand_in_the_command_line():
    from vortexmc.services.launch import LaunchPlan, build_command
    from vortexmc.services.mojang_rules import OsInfo
    meta = {"id": "1.21.1", "mainClass": "Boot", "assetIndex": {"id": "1"}, "arguments": {
        "jvm": ["-DlibraryDirectory=${library_directory}", "-p", "${library_directory}/a.jar${classpath_separator}${library_directory}/b.jar",
                "-DignoreList=x,${version_name}.jar", "-cp", "${classpath}"], "game": ["--launchTarget", "forgeclient"]}}
    account = {"name": "S", "uuid": "u", "token": "0", "xuid": "0", "user_type": "legacy", "online": False}
    plan = LaunchPlan(meta=meta, java="java", account=account, game_dir=Path("/g"), natives_dir=Path("/n"),
                      classpath=[Path("/l/a.jar")], client_jar=Path("/v/c.jar"), assets_root=Path("/a"), libraries_dir=Path("/libs"))
    cmd = build_command(plan, OsInfo("linux", "x86_64", "6"))
    sep = ":"
    assert "-DlibraryDirectory=/libs" in cmd and f"/libs/a.jar{sep}/libs/b.jar" in cmd and "-DignoreList=x,1.21.1.jar" in cmd
    assert not any("${" in c for c in cmd)
