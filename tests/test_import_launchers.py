"""Importing from SKLauncher, TLauncher, Crit Launcher, Lunar Client and FastClient: standard places, what each folder
shape yields (name, game folder, version, loader), the game log as a fallback, and the safety rules (no links, no
version ids that leave versions/, nothing found in an empty folder)."""
import json
import os
from pathlib import Path

import pytest

from vortexmc.services import import_sources as src
from vortexmc.services.import_launchers import log_facts, roots


def write(path: Path, text: str = "") -> Path:
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(text, encoding="utf-8")
    return path


def game(folder: Path, mods=("a.jar",), log: str = "") -> Path:
    for m in mods:
        write(folder / "mods" / m, "jar")
    write(folder / "options.txt", "fov:0")
    if log:
        write(folder / "logs" / "latest.log", log)
    return folder


def by_name(found):
    return {s["name"]: s for s in found}


def test_standard_places_per_os(tmp_path):
    env = {"APPDATA": "C:/U/AppData/Roaming", "LOCALAPPDATA": "C:/U/AppData/Local", "USERPROFILE": "C:/U"}
    win = {k: [str(p) for p in roots(k, "win32", tmp_path, env)] for k in ("sklauncher", "tlauncher", "crit", "lunar", "fastclient")}
    assert win["sklauncher"] == [str(Path("C:/U/AppData/Roaming/.sklauncher"))]
    assert win["crit"] == [str(Path("C:/U/AppData/Local/Programs/crit launcher/launcher_data"))]
    assert win["lunar"] == [str(Path("C:/U/.lunarclient"))] and win["fastclient"] == [str(Path("C:/U/AppData/Roaming/.fastclient"))]
    linux = {k: roots(k, "linux", tmp_path, {}) for k in ("sklauncher", "crit", "lunar", "fastclient")}
    assert linux["sklauncher"] == [tmp_path / ".sklauncher"] and linux["crit"] == [tmp_path / ".local/share/crit-launcher"]
    assert roots("sklauncher", "darwin", tmp_path, {}) == [tmp_path / "Library/Application Support/sklauncher"]
    assert roots("crit", "linux", tmp_path, {"CRIT_LAUNCHER_DATA": "/data/crit"})[0] == Path("/data/crit")
    kinds = {k for k, _ in src.candidates("linux", tmp_path, {})}
    assert {"sklauncher", "tlauncher", "crit", "lunar", "fastclient", "official", "prism"} <= kinds


def test_crit_instances_read_instance_json(tmp_path):
    data = tmp_path / "crit-launcher"
    inst = data / "instances" / "Client Test"
    write(inst / "instance.json", json.dumps({"name": "Client Test", "version": "1.21.11", "loader": "fabric", "loader_version": "0.18.1"}))
    game(inst / "game")
    write(data / "instances" / "Horizon" / "instance.json", json.dumps({"name": "Horizon", "version": "26.3", "loader": "horizon"}))
    game(data / "instances" / "Horizon" / "game")
    write(data / "instances" / "Fresh" / "instance.json", json.dumps({"name": "Fresh", "version": "1.20.1", "loader": "vanilla"}))
    write(data / "accounts.json", '{"token": "never read"}')
    found = by_name(src.read_more("crit", data))
    ct = found["Client Test"]
    assert ct["launcher"] == "Crit Launcher" and ct["root"] == inst / "game" and ct["problem"] == ""
    assert (ct["mapped"]["mc_version"], ct["mapped"]["loader"], ct["mapped"]["loader_version"]) == ("1.21.11", "fabric", "0.18.1")
    assert "Horizon page" in found["Horizon"]["problem"] and "never started" in found["Fresh"]["problem"]
    assert by_name(src.classify(data))["Client Test"]["id"] == ct["id"]                 # the picker finds the same thing
    assert [s["name"] for s in src.classify(inst)] == ["Client Test"]                    # and one picked instance


def test_sklauncher_finds_the_game_folder_and_reads_the_log(tmp_path):
    root = tmp_path / ".sklauncher"
    game(root / "instances" / "Fabric_1.21.4", log="[main/INFO]: Loading Minecraft 1.21.4 with Fabric Loader 0.16.9\n")
    game(root / "instances" / "Nested" / ".minecraft", mods=(), log="[main/INFO]: Minecraft Version: 1.20.1\n")
    write(root / "instances" / "Empty" / "readme.txt", "no game files")
    found = by_name(src.read_more("sklauncher", root))
    assert set(found) == {"Fabric_1.21.4", "Nested"}
    f = found["Fabric_1.21.4"]["mapped"]
    assert (f["mc_version"], f["loader"], f["loader_version"]) == ("1.21.4", "fabric", "0.16.9")
    assert found["Nested"]["root"] == root / "instances" / "Nested" / ".minecraft" and found["Nested"]["mapped"]["mc_version"] == "1.20.1"
    assert set(by_name(src.classify(root))) == {"Fabric_1.21.4", "Nested"}


def test_tlauncher_version_folders_with_their_own_game_files(tmp_path):
    mc = tmp_path / ".minecraft"
    write(mc / "TlauncherProfiles.json", "{}")
    vid = "Fabric 1.21.1"
    write(mc / "versions" / vid / f"{vid}.json", json.dumps({"id": vid, "inheritsFrom": "1.21.1", "libraries": [{"name": "net.fabricmc:fabric-loader:0.16.5"}]}))
    game(mc / "versions" / vid)
    write(mc / "versions" / "1.20.4" / "1.20.4.json", json.dumps({"id": "1.20.4"}))      # a plain version: no game files, not a source
    found = src.read_more("tlauncher", mc)
    assert [s["name"] for s in found] == [vid] and found[0]["launcher"] == "TLauncher"
    assert (found[0]["mapped"]["mc_version"], found[0]["mapped"]["loader"]) == ("1.21.1", "fabric")
    os.remove(mc / "TlauncherProfiles.json")
    assert src.read_more("tlauncher", mc)[0]["launcher"] == "Minecraft Launcher"           # same shape without TLauncher's files


def test_tlauncher_folders_join_the_official_profiles_without_duplicates(tmp_path):
    mc = tmp_path / ".minecraft"
    vid = "1.20.1-forge-47.3.0"
    game(mc / "versions" / vid)
    write(mc / "launcher_profiles.json", json.dumps({"profiles": {"x": {"name": "Forge", "lastVersionId": vid, "gameDir": str(mc / "versions" / vid)}}}))
    found = src.classify(mc)
    assert len([s for s in found if s["root"] == mc / "versions" / vid]) == 1
    assert len(src.detect([("official", mc), ("tlauncher", mc)])) == len(found)


def test_fastclient_root_and_profiles(tmp_path):
    root = tmp_path / ".fastclient"
    game(root, mods=(), log="[Render thread/INFO]: Loading Minecraft 26.3 with Fabric Loader 0.20.1\n")
    write(root / "versions" / "fabric-26.3" / "fabric-26.3.json", json.dumps({"id": "fabric-26.3", "inheritsFrom": "26.3",
          "libraries": [{"name": "net.fabricmc:fabric-loader:0.20.1"}]}))
    game(root / "profiles" / "PvP")
    found = by_name(src.read_more("fastclient", root))
    assert set(found) == {"FastClient", "PvP"}
    assert found["FastClient"]["root"] == root and found["FastClient"]["mapped"]["loader"] == "fabric"
    assert (found["PvP"]["mapped"]["mc_version"], found["PvP"]["mapped"]["loader_version"]) == ("26.3", "0.20.1")   # from the one version file


def test_lunar_brings_mod_folders_with_the_version_from_the_path(tmp_path):
    root = tmp_path / ".lunarclient"
    write(root / "profiles" / "lunar" / "1.21" / "mods" / "sodium.jar", "jar")
    write(root / "profiles" / "lunar" / "1.8" / "mods" / "notes.txt", "no jars")
    (root / "offline").mkdir(parents=True)
    found = src.read_more("lunar", root)
    assert len(found) == 1 and found[0]["launcher"] == "Lunar Client" and found[0]["mapped"]["mc_version"] == "1.21"
    assert found[0]["mapped"]["loader"] == "fabric" and found[0]["root"] == root / "profiles" / "lunar" / "1.21"
    assert [s["id"] for s in src.classify(root)] == [found[0]["id"]]


def test_logs_name_forge_and_neoforge_too(tmp_path):
    read = src.read_small
    write(tmp_path / "a" / "logs" / "latest.log", "ModLauncher running: args [--version, 1.20.1-forge-47.3.0, --launchTarget, forgeclient]\n")
    write(tmp_path / "b" / "logs" / "latest.log", "ModLauncher running: args [--version, 1.21.1, --launchTarget, neoforgeclient]\n")
    assert log_facts(tmp_path / "a", read) == {"mc_version": "1.20.1", "loader": "forge", "loader_version": "47.3.0"}
    assert log_facts(tmp_path / "b", read)["loader"] == "neoforge" and log_facts(tmp_path / "b", read)["mc_version"] == "1.21.1"
    assert log_facts(tmp_path / "none", read) == {"mc_version": "", "loader": "", "loader_version": ""}


@pytest.mark.skipif(not hasattr(os, "symlink"), reason="no symlinks")
def test_links_and_odd_version_ids_are_never_followed(tmp_path):
    outside = game(tmp_path / "outside")
    root = tmp_path / ".sklauncher"
    (root / "instances").mkdir(parents=True)
    try:
        os.symlink(outside, root / "instances" / "Linked", target_is_directory=True)
    except OSError:
        pytest.skip("cannot make symlinks here")
    assert src.read_more("sklauncher", root) == []
    mc = tmp_path / ".minecraft"
    game(mc / "versions" / "..x")
    write(tmp_path / "x" / "x.json", json.dumps({"id": "x", "libraries": [{"name": "net.fabricmc:fabric-loader:9"}]}))
    found = src.read_more("tlauncher", mc)
    assert all(s["mapped"]["loader"] != "fabric" for s in found)                          # nothing read from outside versions/


def test_an_unrelated_folder_yields_nothing(tmp_path):
    write(tmp_path / "docs" / "notes.txt", "hello")
    assert src.classify(tmp_path / "docs") == []
    for kind in ("sklauncher", "tlauncher", "crit", "lunar", "fastclient"):
        assert src.read_more(kind, tmp_path / "missing") == []
