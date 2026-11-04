"""M10: JVM presets, memory recommendation, Fast mode (against the fake Modrinth)."""
import json

import pytest

from contentfx import JAR, LIB, j, mver, world  # noqa: F401  (world is a fixture)
from vortexmc.api import Api
from vortexmc.core.errors import ValidationError
from vortexmc.core.events import EventBus
from vortexmc.core.tasks import Task
from vortexmc.services import perf
from vortexmc.services.fast_mode import CURATED, FastMode, check_slugs
from vortexmc.services.instances import split_args
from vortexmc.core.security import risky_jvm_args


# --- presets ---
def test_presets_are_clean_arguments():
    for pid, p in perf.PRESETS.items():
        assert not risky_jvm_args(p["args"]), pid
        assert not any(a.startswith(("-Xmx", "-Xms", "-jar")) for a in p["args"]), pid
        gcs = [a for a in p["args"] if a.endswith("GC") and a.startswith("-XX:+Use")]
        assert len(gcs) == 1
        if any(a.startswith(("-XX:G1New", "-XX:G1MaxNew", "-XX:G1Reserve")) for a in p["args"]):
            exp = p["args"].index("-XX:+UnlockExperimentalVMOptions")
            assert all(exp < p["args"].index(a) for a in p["args"] if a.startswith(("-XX:G1New", "-XX:G1MaxNew", "-XX:G1Reserve")))


def test_detect_none_preset_custom():
    assert perf.detect("") == {"preset": "none", "extra": []}
    text = " ".join(perf.PRESETS["balanced"]["args"])
    assert perf.detect(text) == {"preset": "balanced", "extra": []}
    assert perf.detect(text + " -Dfoo=1") == {"preset": "balanced", "extra": ["-Dfoo=1"]}
    assert perf.detect("-Dfoo=1")["preset"] == "custom"
    assert perf.detect("'unclosed")["preset"] == "custom"


def test_mix_replaces_preset_and_keeps_own_arguments():
    low = perf.mix("-Dfoo=1", "low")
    assert split_args(low)[-1] == "-Dfoo=1" and perf.detect(low)["preset"] == "low"
    big = perf.mix(low, "big")
    assert perf.detect(big) == {"preset": "big", "extra": ["-Dfoo=1"]}
    assert "G1HeapRegionSize=4M" not in big
    assert perf.mix(big, "none") == "-Dfoo=1"
    assert perf.mix("", "none") == ""


def test_mix_refuses_what_it_cannot_rewrite_safely_and_unknown_presets():
    with pytest.raises(ValidationError):
        perf.mix('-Dname="a b"', "low")
    with pytest.raises(ValidationError):
        perf.mix("", "turbo")


def test_preset_for_memory():
    assert [perf.preset_for_memory(m) for m in (2048, 3072, 4096, 8192, 12288)] == ["low", "low", "balanced", "balanced", "big"]


# --- recommendation ---
def test_recommendation_grows_with_mods_and_respects_the_computer(world):
    p = perf.Perf(world.instances, lambda i: False)
    small, big = p.recommend("1.21.1", 0, 32768), p.recommend("1.21.1", 150, 32768)
    assert 2048 <= small < big <= 8192
    assert p.recommend("1.21.1", 150, 4096) <= 3072          # 75% of the computer
    assert p.recommend("1.21.1", 0, 1024) >= perf.MIN_MB
    assert p.recommend("1.21.1", 0, 32768) % 512 == 0


def test_view_counts_mods_and_reads_preset(world):
    game = world.instances.game_dir(world.instance["id"])
    (game / "mods").mkdir()
    (game / "mods" / "a.jar").write_bytes(JAR)
    (game / "mods" / "b.jar.disabled").write_bytes(JAR)
    p = perf.Perf(world.instances, lambda i: False)
    v = p.view(world.instance["id"])
    assert v["mod_count"] == 1 and v["preset"] == "none" and v["memory_mb"] == 4096
    assert v["max_mb"] >= 1024 and {x["id"] for x in v["presets"]} == {"low", "balanced", "big"}
    assert p.apply_preset(world.instance["id"], "balanced")["preset"] == "balanced"
    assert world.instances.get(world.instance["id"])["jvm_args"].startswith("-XX:+UnlockExperimentalVMOptions")
    assert p.apply_preset(world.instance["id"], "none")["preset"] == "none"


def test_horizon_and_running_instances_are_refused(world):
    h = world.instances.create("H", "26.3", kind="horizon")
    p = perf.Perf(world.instances, lambda i: i == world.instance["id"])
    with pytest.raises(ValidationError):
        p.view(h["id"])
    with pytest.raises(ValidationError):
        p.apply_preset(world.instance["id"], "low")


# --- fast mode ---
def publish_fast(w, slugs=("sodium", "lithium"), mc="1.21.1"):
    for n, slug in enumerate(slugs):
        pid = slug.upper()[:6]
        body = JAR + bytes([n])
        w.server.files[f"/v2/project/{slug}/version"] = j([mver(f"v{slug}", pid, "1.0", mc=(mc,), body=body, host=w.server.base,
                                                                 filename=f"{slug}-1.0.jar")])
        w.server.files[f"/cdn/{slug}-1.0.jar"] = body
    return w


def fast(w):
    return FastMode(w.content, w.instances, lambda i: i in w.active)


def test_check_slugs_is_an_allowlist():
    assert check_slugs(None) is None
    assert check_slugs(["sodium", "sodium"]) == ["sodium"]
    for bad in ("sodium", ["evil-mod"], [1], ["sodium"] * 20, {"a": 1}):
        with pytest.raises(ValidationError):
            check_slugs(bad)


def test_catalog_marks_available_and_missing(world):
    publish_fast(world)
    rows = {r["slug"]: r for r in fast(world).catalog("1.21.1", world.instance["id"])}
    assert set(rows) == {c[0] for c in CURATED}
    assert rows["sodium"]["available"] and rows["sodium"]["version"] == "1.0"
    assert not rows["modernfix"]["available"] and rows["modernfix"]["reason"]
    assert not any(r["installed"] for r in rows.values())


def test_catalog_hides_builds_for_other_minecraft_versions(world):
    publish_fast(world, mc="1.20.1")
    assert not any(r["available"] for r in fast(world).catalog("1.21.1"))


def test_install_adds_available_mods_and_reports_the_rest(world):
    publish_fast(world)
    task = Task("t", EventBus())
    res = fast(world).install(world.instance["id"], None, task)
    assert sorted(res["added"]) == ["Lithium", "Sodium"] and res["files"] == 2
    assert {s["slug"] for s in res["skipped"]} == {"ferrite-core", "modernfix", "immediatelyfast", "entityculling"}
    mods = world.instances.game_dir(world.instance["id"]) / "mods"
    assert sorted(f.name for f in mods.iterdir()) == ["lithium-1.0.jar", "sodium-1.0.jar"]
    assert "2 performance mods, 4 skipped" in task.message or "Added 2" in task.message
    again = fast(world).install(world.instance["id"], None, Task("t", EventBus()))
    assert again["added"] == [] and again["files"] == 0      # already there: nothing to do


def test_install_only_what_was_chosen(world):
    publish_fast(world)
    res = fast(world).install(world.instance["id"], ["lithium"], Task("t", EventBus()))
    assert res["added"] == ["Lithium"] and res["skipped"] == []


def test_install_refuses_wrong_instances(world):
    publish_fast(world)
    vanilla = world.instances.create("V", "1.21.1")
    quilt = world.instances.create("Q", "1.21.1", loader="quilt", loader_version="1")
    horizon = world.instances.create("H", "26.3", kind="horizon")
    for inst in (vanilla, quilt, horizon):
        with pytest.raises(ValidationError):
            fast(world).install(inst["id"], None, Task("t", EventBus()))
    world.active.add(world.instance["id"])
    with pytest.raises(ValidationError):
        fast(world).install(world.instance["id"], None, Task("t", EventBus()))


def test_a_hash_mismatch_installs_nothing(world):
    publish_fast(world)
    world.server.files["/cdn/lithium-1.0.jar"] = LIB   # not what Modrinth's hash says
    with pytest.raises(Exception):
        fast(world).install(world.instance["id"], None, Task("t", EventBus()))
    mods = world.instances.game_dir(world.instance["id"]) / "mods"
    assert not mods.exists() or not list(mods.iterdir())


def test_bridge_methods_validate(ctx):
    api = Api(ctx)
    bad = api.install_fast_mods("nope", ["sodium"])
    assert bad["ok"] is False
    assert api.apply_jvm_preset("x", "turbo")["ok"] is False
    assert api.create_fast_instance({"mc_version": 5})["ok"] is False
    assert api.get_performance("")["ok"] is False


def test_create_fast_instance_end_to_end(ctx, monkeypatch, world):
    publish_fast(world)
    api = Api(ctx)
    g = api._game
    monkeypatch.setattr(g.mojang, "entry", lambda v: {"id": v})
    monkeypatch.setattr(g.loaders.meta, "resolve", lambda loader, mc, build: {"version": "0.16.9"})
    g.fast = FastMode(world.content, g.instances, lambda i: False)   # the fake Modrinth
    monkeypatch.setattr(g.fast, "install", lambda iid, chosen, task: {"added": [], "skipped": [], "files": 0})
    res = api.create_fast_instance({"mc_version": "1.21.1", "name": "  ", "mods": ["sodium", "lithium"]})
    assert res["ok"], res
    inst = res["data"]["instance"]
    assert inst["loader"] == "fabric" and inst["name"] == "1.21.1 Fast"
    assert inst["memory_mb"] % 512 == 0 and perf.detect(inst["jvm_args"])["preset"] in perf.PRESETS
    plain = api.create_fast_instance({"mc_version": "1.21.1", "tune": False})
    assert plain["data"]["instance"]["jvm_args"] == "" and plain["data"]["instance"]["memory_mb"] == 4096
    assert api.create_fast_instance({"mc_version": "1.21.1", "mods": ["evil"]})["ok"] is False
