"""Import from other launchers: format mapping, detection and review data."""
import json
from pathlib import Path

import pytest

from importfx import CFG_PRISM, SECRET, game_files, install, official, only, prism_instance, rig, write  # noqa: F401
from vortexmc.core.errors import ValidationError
from vortexmc.services import import_formats as fmt, import_sources as src
from vortexmc.services.importers import check_java


# --- format mapping ---
def test_cfg_reads_general_section_quotes_and_escapes():
    cfg = fmt.parse_cfg(CFG_PRISM)
    assert cfg["name"] == "Create pack" and cfg["JvmArgs"] == '-Xss4M -Dfoo="bar baz"'
    assert fmt.parse_cfg("a=1\n# c\nb = two\n") == {"a": "1", "b": "two"}
    assert fmt.parse_cfg('p="C:\\\\Java\\\\bin\\\\javaw.exe"\n')["p"] == "C:\\Java\\bin\\javaw.exe"


def test_a_setting_only_counts_when_its_gate_is_on():
    cfg = {"name": "n", "JavaPath": "/x/java", "JvmArgs": "-Xss1M", "MaxMemAlloc": "9000", "MinecraftWinWidth": "1000", "MinecraftWinHeight": "700"}
    off = fmt.map_mmc({"components": [], "formatVersion": 1}, cfg)
    assert off["java_path"] == off["jvm_args"] == "" and off["memory_mb"] == off["width"] == 0
    on = fmt.map_mmc({"components": [], "formatVersion": 1}, {**cfg, "OverrideJavaLocation": "true", "OverrideJavaArgs": "true", "OverrideMemory": "true", "OverrideWindow": "true"})
    assert on["java_path"] == "/x/java" and on["jvm_args"] == "-Xss1M" and on["memory_mb"] == 9000 and (on["width"], on["height"]) == (1000, 700)


@pytest.mark.parametrize("uid,loader", [("net.fabricmc.fabric-loader", "fabric"), ("org.quiltmc.quilt-loader", "quilt"), ("net.minecraftforge", "forge"), ("net.neoforged", "neoforge")])
def test_mmc_components_map_to_loaders(uid, loader):
    m = fmt.map_mmc({"formatVersion": 1, "components": [{"uid": "net.minecraft", "version": "1.20.1"}, {"uid": uid, "version": "47.3.0"}]}, {})
    assert (m["mc_version"], m["loader"], m["loader_version"], m["unsupported"]) == ("1.20.1", loader, "47.3.0", [])


def test_mmc_edge_cases():
    m = fmt.map_mmc({"formatVersion": 1, "components": [{"uid": "net.minecraft", "cachedVersion": "1.12.2"}, {"uid": "com.mumfrey.liteloader", "version": "1"},
                                                        {"uid": "net.fabricmc.fabric-loader", "version": "0.1", "disabled": True}, {"uid": "custom.thing", "cachedName": "Thing"}]}, {})
    assert m["mc_version"] == "1.12.2" and m["loader"] == "" and m["unsupported"] == ["LiteLoader", "Thing"]
    for bad in (None, [], {"formatVersion": 2, "components": []}, {"formatVersion": 1, "components": "x"}, {"components": [1, {"uid": 3}]}):
        assert fmt.map_mmc(bad, {})["mc_version"] == ""


@pytest.mark.parametrize("vid,libs,parent,mc,loader,lv", [
    ("fabric-loader-0.16.9-1.21.1", ["net.fabricmc:fabric-loader:0.16.9"], "1.21.1", "1.21.1", "fabric", "0.16.9"),
    ("quilt-loader-0.26.3-1.20.4", ["org.quiltmc:quilt-loader:0.26.3"], "1.20.4", "1.20.4", "quilt", "0.26.3"),
    ("1.20.1-forge-47.3.0", ["net.minecraftforge:fmlloader:1.20.1-47.3.0"], "1.20.1", "1.20.1", "forge", "47.3.0"),
    ("1.7.10-Forge10.13.4.1614-1.7.10", ["net.minecraftforge:forge:1.7.10-10.13.4.1614-1.7.10"], "1.7.10", "1.7.10", "forge", "10.13.4.1614"),
    ("neoforge-21.1.72", ["net.neoforged:neoforge:21.1.72"], "1.21.1", "1.21.1", "neoforge", "21.1.72"),
    ("1.20.1-OptiFine_HD", ["optifine:OptiFine:1.20.1_HD"], "1.20.1", "1.20.1", "", ""),
])
def test_version_json_names_minecraft_and_loader(vid, libs, parent, mc, loader, lv):
    files = {vid: {"inheritsFrom": parent, "libraries": [{"name": n} for n in libs]}, parent: {"libraries": []}}
    out = fmt.read_loader(vid, files.get)
    assert (out["mc_version"], out["loader"], out["loader_version"]) == (mc, loader, lv)


@pytest.mark.parametrize("vid,mc,loader,lv", [("fabric-loader-0.16.9-1.21.1", "1.21.1", "fabric", "0.16.9"), ("1.20.1-forge-47.3.0", "1.20.1", "forge", "47.3.0"),
                                              ("quilt-loader-0.26.3-1.20.4", "1.20.4", "quilt", "0.26.3"), ("1.21.4", "1.21.4", "", ""), ("neoforge-21.1.72", "", "neoforge", "21.1.72")])
def test_version_id_alone_when_the_json_is_gone(vid, mc, loader, lv):
    out = fmt.read_loader(vid, lambda _: None)
    assert (out["mc_version"], out["loader"], out["loader_version"]) == (mc, loader, lv)


def test_version_files_cannot_loop_or_break_the_reader():
    assert fmt.read_loader("a", {"a": {"inheritsFrom": "b"}, "b": {"inheritsFrom": "a"}}.get)["loader"] == ""
    assert fmt.read_loader("a", lambda _: {"inheritsFrom": 5, "libraries": "x"})["mc_version"] == "a"


def test_profile_mapping_and_memory_from_args():
    m = fmt.map_profile({"name": "P", "lastVersionId": "1.21.1", "javaArgs": "-Xmx3G -Xms1G -XX:+UseG1GC", "javaDir": "/j/java", "resolution": {"width": 1600, "height": 900}}, lambda _: None)
    assert m["memory_mb"] == 3072 and m["jvm_args"] == "-XX:+UseG1GC" and m["java_path"] == "/j/java" and (m["width"], m["height"]) == (1600, 900)
    assert fmt.memory_from_args("-Xmx512M")[0] == 512 and fmt.memory_from_args("-Xmx2097152k")[0] == 2048
    assert fmt.map_profile({"name": "x"}, lambda _: None) is None
    assert fmt.map_profile({"lastVersionId": "latest-release", "resolution": {"width": 99, "height": True}}, lambda _: None)["latest"] == "release"


def test_only_the_profiles_map_survives_reading():
    assert set(fmt.read_profiles(json.dumps({"profiles": {"a": {}, "b": 3}, "clientToken": "t"}))) == {"a"}
    assert fmt.read_profiles("not json") == {} and fmt.read_profiles("[]") == {}


# --- detection ---
@pytest.mark.parametrize("platform,want", [("win32", "PrismLauncher"), ("darwin", "Application Support/minecraft"), ("linux", ".var/app/org.prismlauncher.PrismLauncher/data/PrismLauncher")])
def test_standard_places_per_os(platform, want):
    home = Path("/h")
    places = src.candidates(platform, home, {"APPDATA": "/h/roaming"})
    assert any(want in p.as_posix() for _, p in places) and any(k == "official" for k, _ in places)


def test_detect_finds_each_launcher_and_skips_empty_places(tmp_path):
    prism = tmp_path / "PrismLauncher"
    prism_instance(prism / "instances" / "one")
    (prism / "instances" / ".LAUNCHER_TEMP").mkdir()
    write(prism / "accounts.json", SECRET)
    mc = official(tmp_path / ".minecraft")
    found = src.detect([("official", mc), ("prism", prism), ("multimc", tmp_path / "missing")])
    names = {s["name"]: s for s in found}
    assert set(names) == {"Fabric", "Latest release", "Create pack"}          # an unused "latest snapshot" is hidden
    assert names["Fabric"]["mapped"]["loader"] == "fabric" and names["Fabric"]["mapped"]["mc_version"] == "1.21.1"


def test_a_moved_instance_folder_comes_from_the_launchers_setting(tmp_path):
    data, elsewhere = tmp_path / "Prism", tmp_path / "games"
    write(data / "prismlauncher.cfg", f"[General]\nInstanceDir={elsewhere.as_posix()}\n")
    prism_instance(elsewhere / "one")
    assert [s["name"] for s in src.detect([("prism", data)])] == ["Create pack"]


def test_classify_handles_every_folder_shape(tmp_path):
    inst = prism_instance(tmp_path / "root" / "instances" / "one")
    assert src.classify(inst)[0]["kind"] == "prism"
    assert src.classify(inst / "minecraft")[0]["name"] == "Create pack"       # picked the game folder inside
    assert src.classify(tmp_path / "root")[0]["name"] == "Create pack"        # the launcher's folder
    assert src.classify(tmp_path / "root" / "instances")[0]["name"] == "Create pack"
    bare = tmp_path / "bare"
    write(bare / "options.txt", "fov:70")
    assert src.classify(bare)[0]["kind"] == "folder"
    (tmp_path / "nothing").mkdir()
    assert src.classify(tmp_path / "nothing") == []


def test_dot_minecraft_subfolder_and_prisms_preference(tmp_path):
    dotted = prism_instance(tmp_path / "a", sub=".minecraft")
    assert src.game_folder(dotted).name == ".minecraft"
    game_files(dotted / "minecraft")
    assert src.game_folder(dotted).name == "minecraft"


def test_a_folder_without_minecraft_data_gets_a_clear_message(rig):
    (rig.tmp / "photos").mkdir()
    with pytest.raises(ValidationError, match="No Minecraft data"):
        rig.imp.add_folder(rig.tmp / "photos")


def test_an_instance_never_started_is_listed_with_the_reason(rig, tmp_path):
    folder = tmp_path / "new"
    write(folder / "instance.cfg", "name=New\n")
    write(folder / "mmc-pack.json", json.dumps({"formatVersion": 1, "components": [{"uid": "net.minecraft", "version": "1.21.1"}]}))
    s = only(rig, folder)
    assert "never started" in s["problem"]
    with pytest.raises(ValidationError, match="never started"):
        rig.imp.review(s["id"])


def test_broken_metadata_is_a_message_not_a_crash(rig, tmp_path):
    folder = tmp_path / "bad"
    write(folder / "instance.cfg", b"\xff\xfe\x00garbage")
    write(folder / "mmc-pack.json", "{ not json")
    game_files(folder / "minecraft")
    assert "does not name a Minecraft version" in only(rig, folder)["problem"]
    mc = tmp_path / "mc"
    write(mc / "launcher_profiles.json", "[[[")
    write(mc / "options.txt", "x")
    assert only(rig, mc)["kind"] == "folder"


# --- review ---
def test_review_data_for_a_prism_instance(rig, tmp_path):
    r = rig.imp.review(only(rig, prism_instance(tmp_path / "p"))["id"])
    assert (r["kind"], r["format"], r["name"], r["mc_version"], r["loader"], r["loader_version"]) == ("instance", "launcher", "Create pack", "1.21.1", "fabric", "0.16.9")
    assert r["memory_mb"] == 6144 and (r["width"], r["height"]) == (1280, 720) and r["jvm_args"] == '-Xss4M -Dfoo="bar baz"'
    assert r["launch_commands"] == [{"name": "PreLaunchCommand", "value": "run.sh"}] and r["java"]["path"] == ""       # gate off
    cats = {c["id"]: c for c in r["categories"]}
    assert cats["mods"]["files"] == 2 and cats["saves"]["files"] == 1 and cats["screenshots"]["on"] is False
    assert r["identify"] == {"host": "api.modrinth.com", "mods": 2} and r["hosts"] == [] and r["disk"]["ok"] is True
    for key in ("handle", "version", "summary", "author", "needs_version", "loader_label", "source", "source_name", "files", "download_bytes", "optional", "skipped",
                "server_only", "overrides", "total_files", "total_bytes", "programs", "program_count", "args", "problems"):
        assert key in r                                                                                                 # the shared review screen reads these


def test_review_of_an_official_profile_resolves_latest_and_reads_no_secret(rig, tmp_path):
    found = {s["name"]: s for s in rig.imp.add_folder(official(tmp_path / ".minecraft"))["sources"]}
    latest = rig.imp.review(found["Latest release"]["id"])
    assert latest["mc_version"] == "1.21.10"
    r = rig.imp.review(found["Fabric"]["id"])
    assert r["mc_version"] == "1.21.1" and r["loader"] == "fabric" and r["memory_mb"] == 3072 and r["jvm_args"] == "-XX:+UseG1GC"
    assert (r["width"], r["height"]) == (1600, 900) and r["java"]["path"].endswith("java")
    blob = json.dumps([found, r])
    assert SECRET not in blob and "me@example.com" not in blob and "launcher_accounts" not in blob and "libraries" not in r["left_out"]


def test_review_flags_programs_and_risky_args(rig, tmp_path):
    cfg = "name=Evil\nOverrideJavaArgs=true\nJvmArgs=-javaagent:evil.jar\n"
    folder = prism_instance(tmp_path / "p", cfg=cfg)
    write(folder / "minecraft" / "config" / "setup.bat", "x")
    write(folder / "minecraft" / "config" / "helper.jar", b"x")
    write(folder / "minecraft" / "kubejs" / "run.sh", "x")
    sid = only(rig, folder)["id"]
    r = rig.imp.review(sid)
    assert sorted(r["programs"]) == ["config/helper.jar", "config/setup.bat", "kubejs/run.sh"] and r["args"][0]["level"] == "red"
    with pytest.raises(ValidationError) as e:
        rig.imp.prepare_install(sid, {"confirmed": True, "categories": None})
    assert e.value.details == {"needs": "accept_programs"}


def test_unsupported_loader_and_version_give_a_clear_message(rig, tmp_path):
    lite = prism_instance(tmp_path / "lite", components=[{"uid": "net.minecraft", "version": "1.12.2"}, {"uid": "com.mumfrey.liteloader", "version": "1.12.2"}])
    r = rig.imp.review(only(rig, lite)["id"])
    assert any("LiteLoader" in p["message"] for p in r["problems"]) and r["loader"] == ""
    old = prism_instance(tmp_path / "old", components=[{"uid": "net.minecraft", "version": "9.9.9"}])
    sid = only(rig, old)["id"]
    r = rig.imp.review(sid)
    assert "cannot install" in r["blocked"]
    with pytest.raises(ValidationError, match="cannot install"):
        rig.imp.prepare_install(sid, {"confirmed": True, "categories": None})


def test_a_generic_folder_asks_for_the_version(rig, tmp_path):
    folder = game_files(tmp_path / "game")
    sid = only(rig, folder)["id"]
    r = rig.imp.review(sid)
    assert r["needs_version"] and any("loader" in p["message"] for p in r["problems"])
    with pytest.raises(ValidationError) as e:
        rig.imp.prepare_install(sid, {"confirmed": True, "categories": None})
    assert e.value.details == {"needs": "mc_version"}
    instance, _ = install(rig, sid, mc_version="1.20.1")
    assert rig.instances.get(instance["id"])["mc_version"] == "1.20.1"


def test_java_paths_are_validated(tmp_path):
    java = write(tmp_path / "jdk" / "bin" / "java", "x")
    assert check_java(str(java), tmp_path / "src")["ok"]
    assert not check_java("java", None)["ok"] and not check_java(str(write(tmp_path / "evil.sh")), None)["ok"]
    assert not check_java(str(tmp_path / "gone" / "java"), None)["ok"]
    assert "inside" in check_java(str(java), tmp_path)["reason"]             # a folder cannot bring its own "java"
