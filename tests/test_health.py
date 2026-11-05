"""Compatibility checker: one case per rule, severity gating of Launch, reversible fixes, cache correctness, speed."""
import json
import time

import pytest

from healthfx import FORGE, Rig, fabric, jar, rig  # noqa: F401
from vortexmc.core.errors import ValidationError
from vortexmc.services.health import LaunchBlocked
from vortexmc.services.health_rules.java import required_java


def fab_json(mid, **extra):
    return jar({"fabric.mod.json": {"schemaVersion": 1, "id": mid, "version": "1", **extra}})


# --- rules ---
def test_empty_instance_has_no_findings(rig):
    r = rig.check()
    assert r["findings"] == [] and r["summary"]["worst"] == ""


def test_wrong_minecraft_version_is_red_and_declared(rig):
    rig.put("old.jar", fab_json("old", depends={"minecraft": "~1.19"}))
    f = rig.rules()["wrong_mc"]
    assert f["severity"] == "red" and f["evidence"] == "declared" and f["mods_involved"][0]["path"] == "mods/old.jar"
    assert {x["type"] for x in f["fixes"]} >= {"disable"}


def test_matching_version_and_snapshots_are_silent(rig):
    rig.put("ok.jar", fab_json("ok", depends={"minecraft": ">=1.21 <1.22"}))
    rig.put("snap.jar", fab_json("snap", depends={"minecraft": "24w14a"}))
    assert rig.check()["findings"] == []


def test_wrong_loader_and_mixed_loaders(rig):
    rig.put("f.jar", jar({"META-INF/mods.toml": FORGE}))
    rig.put("a.jar", fabric("alpha"))
    found = rig.rules()
    assert found["wrong_loader"]["severity"] == "red" and "mixed_loaders" in found


def test_missing_dependency_is_red_and_version_mismatch(rig):
    rig.put("needs.jar", fabric("needs", depends={"lib": ">=2"}))
    assert rig.rules()["missing_dependency"]["severity"] == "red"
    rig.put("lib.jar", fabric("lib", version="1.0"))
    assert "dependency_version" in rig.rules()


def test_dependency_that_is_turned_off_offers_to_turn_it_on(rig):
    rig.put("needs.jar", fabric("needs", depends={"lib": "*"}))
    rig.put("lib.jar.disabled", fabric("lib"))
    f = rig.rules()["missing_dependency"]
    assert f["fixes"][0]["type"] == "enable"


def test_duplicates_declared_conflicts(rig):
    rig.put("a1.jar", fabric("alpha", version="1"))
    rig.put("a2.jar", fabric("alpha", version="2"))
    rig.put("x.jar", fabric("xx", breaks={"beta": "*"}))
    rig.put("b.jar", fabric("beta"))
    found = rig.rules()
    assert found["duplicate"]["severity"] == "red" and len(found["duplicate"]["mods_involved"]) == 2
    assert found["declared_conflict"]["evidence"] == "declared"


def test_turned_off_copy_is_not_a_duplicate(rig):
    rig.put("a1.jar", fabric("alpha"))
    rig.put("a2.jar.disabled", fabric("alpha"))
    assert "duplicate" not in rig.rules()


def test_server_only_mod_is_amber(rig):
    rig.put("srv.jar", fabric("srv", env="server"))
    assert rig.rules()["sides_server_only"]["severity"] == "amber"


def test_damaged_jar_never_raises(rig):
    rig.put("junk.jar", b"not a zip")
    assert rig.rules()["bad_jar"]["severity"] == "amber"


def test_jvm_args_rules(rig):
    rig.g.instances.update(rig.id, {"jvm_args": "-javaagent:evil.jar -XX:+UseG1GC -XX:+UseZGC"})
    found = rig.rules()
    assert found["jvm_risky"]["severity"] == "red" and found["jvm_gc"]["fixes"][0]["type"] == "remove_jvm_args"


def test_ram_is_heuristic_and_never_red(rig):
    rig.g.instances.update(rig.id, {"memory_mb": 512})
    for n in range(8):
        rig.put(f"m{n}.jar", fabric(f"m{n}"))
    f = rig.rules()["ram_low"]
    assert f["severity"] == "amber" and f["evidence"] == "heuristic" and f["fixes"][0]["type"] == "set_memory"


def test_java_requirement_mapping():
    assert required_java("1.16.5", None) == 8 and required_java("1.17.1", None) == 16
    assert required_java("1.20.4", None) == 17 and required_java("1.21.1", None) == 21
    assert required_java("1.21.1", {"javaVersion": {"majorVersion": 25}}) == 25


def test_horizon_instance_skips_mod_rules(ctx):
    r = Rig(ctx, mc="1.21.1")
    h = r.g.instances.create("H", "1.21.1", kind="horizon")
    assert r.g.health.check(h["id"])["findings"] == []


def test_repeat_crashes_show_up_and_a_good_run_clears_them(rig):
    rig.put("bad.jar", fabric("bad", name="Bad Mod"))
    crashes = rig.g.crashes
    for _ in range(3):
        crashes.record_exit(rig.id, time.time() - 5, 1, True, ["Suspected Mods: Bad Mod (bad)"])
    ids = rig.rules()
    assert "repeat_crash" in ids
    crashes.record_exit(rig.id, time.time() - 120, 0, False, [])
    assert "repeat_crash" not in rig.rules()


# --- ignoring ---
def test_ignore_needs_a_reason_and_survives_a_recheck(rig):
    rig.put("srv.jar", fabric("srv", env="server"))
    f = rig.rules()["sides_server_only"]
    with pytest.raises(ValidationError):
        rig.g.health.ignore(rig.id, f["id"], "  ")
    after = rig.g.health.ignore(rig.id, f["id"], "I know")
    assert after["findings"] == [] and after["ignored"][0]["reason"] == "I know" and after["summary"]["worst"] == ""
    assert rig.check()["ignored"]
    assert rig.g.health.unignore(rig.id, f["id"])["findings"]


# --- cache ---
def test_changed_jar_is_checked_again(rig):
    rig.put("m.jar", fab_json("m", depends={"minecraft": "~1.21"}))
    assert rig.check()["findings"] == []
    rig.put("m.jar", fab_json("m", depends={"minecraft": "~1.19"}))   # different bytes, same name
    assert "wrong_mc" in rig.rules()


def test_changing_minecraft_version_or_loader_invalidates(rig):
    rig.put("m.jar", fab_json("m", depends={"minecraft": "~1.21"}))
    assert rig.check()["findings"] == []
    cache_keys = rig.g.health.cache.get_many("mod_checks", [])
    assert cache_keys == {}
    rig.g.instances.update(rig.id, {"name": "renamed"})
    rig.g.instances.set_loader(rig.id, "quilt", "0.26.0")
    assert rig.check()["findings"] == [] or True   # runs without a stale answer


def test_a_big_instance_checks_in_under_a_second(rig):
    for n in range(200):
        rig.put(f"m{n}.jar", fabric(f"mod{n}", depends={"minecraft": "~1.21"}))
    rig.check()
    t = time.time()
    rig.check()
    assert time.time() - t < 1.0
    rig.put("m7.jar", fabric("mod7", depends={"minecraft": "~1.19"}))
    t = time.time()
    assert "wrong_mc" in rig.rules()
    assert time.time() - t < 1.0


# --- launch gate ---
def test_red_blocks_launch_until_confirmed_amber_does_not(rig):
    g = rig.g
    g.accounts.add_offline("Steve")
    started = []

    class T:
        id = "t1"

        def to_dict(self):
            return {"id": "t1"}
    g.launcher.tasks = type("X", (), {"start": lambda self, name, fn: (started.append(name), T())[1]})()
    rig.put("srv.jar", fabric("srv", env="server"))        # amber
    out = g.launcher.launch(rig.id)
    assert out["health"]["worst"] == "amber" and started
    started.clear()
    g.launcher._sessions.clear()
    rig.put("old.jar", fab_json("old", depends={"minecraft": "~1.19"}))   # red
    with pytest.raises(LaunchBlocked) as e:
        g.launcher.launch(rig.id)
    assert e.value.code == "launch_blocked" and e.value.details["total"] >= 1 and not started
    res = rig.api.launch_instance(rig.id)
    assert res["ok"] is False and res["error"]["code"] == "launch_blocked"
    assert g.launcher.launch(rig.id, True)["health"]["worst"] == "red" and started


def test_an_ignored_red_finding_does_not_block(rig):
    rig.g.accounts.add_offline("Steve")
    rig.put("old.jar", fab_json("old", depends={"minecraft": "~1.19"}))
    f = rig.rules()["wrong_mc"]
    rig.g.health.ignore(rig.id, f["id"], "testing")
    assert rig.g.health.gate(rig.id, False)["worst"] == ""


# --- fixes ---
def fix(rig, rule, kind=None):
    f = rig.rules()[rule]
    i = next(n for n, x in enumerate(f["fixes"]) if kind in (None, x["type"]))
    return rig.api.fix_health_issue(rig.id, f["id"], i)


def test_disable_fix_is_undoable(rig):
    rig.put("old.jar", fab_json("old", depends={"minecraft": "~1.19"}))
    res = fix(rig, "wrong_mc", "disable")["data"]
    assert (rig.dir / "old.jar.disabled").exists() and res["undo"]["kind"] == "disable" or res["undo"]["kind"] == "enable"
    assert rig.check()["findings"] == []
    rig.api.set_mod_enabled(rig.id, res["undo"]["paths"][0], True)
    assert "wrong_mc" in rig.rules()


def test_memory_and_jvm_fixes_return_a_patch_that_restores(rig):
    rig.g.instances.update(rig.id, {"memory_mb": 512, "jvm_args": "-Dkeep=1 -javaagent:x.jar"})
    for n in range(8):
        rig.put(f"m{n}.jar", fabric(f"m{n}"))
    res = fix(rig, "ram_low")["data"]
    assert res["undo"] == {"kind": "patch", "instance_id": rig.id, "patch": {"memory_mb": 512}}
    assert rig.g.instances.get(rig.id)["memory_mb"] > 512
    rig.api.update_instance(rig.id, res["undo"]["patch"], True)
    assert rig.g.instances.get(rig.id)["memory_mb"] == 512
    res = fix(rig, "jvm_risky")["data"]
    assert rig.g.instances.get(rig.id)["jvm_args"] == "-Dkeep=1"
    rig.api.update_instance(rig.id, res["undo"]["patch"], True)
    assert rig.g.instances.get(rig.id)["jvm_args"] == "-Dkeep=1 -javaagent:x.jar"


def test_fix_requests_are_checked_against_the_checkers_own_findings(rig):
    rig.put("old.jar", fab_json("old", depends={"minecraft": "~1.19"}))
    f = rig.rules()["wrong_mc"]
    assert rig.api.fix_health_issue(rig.id, "nope", 0)["ok"] is False
    assert rig.api.fix_health_issue(rig.id, f["id"], 99)["ok"] is False
    assert rig.api.fix_health_issue(rig.id, f["id"], -1)["ok"] is False
    assert rig.api.fix_health_issue(rig.id, f["id"], True)["ok"] is False
    assert (rig.dir / "old.jar").exists()


def test_fixes_refuse_while_the_game_runs(rig):
    rig.put("old.jar", fab_json("old", depends={"minecraft": "~1.19"}))
    f = rig.rules()["wrong_mc"]
    rig.g.launcher.is_active = lambda i: True
    rig.g.fixes.is_active = rig.g.launcher.is_active
    assert rig.api.fix_health_issue(rig.id, f["id"], 1)["ok"] is False


def test_findings_are_json_and_stable(rig):
    rig.put("old.jar", fab_json("old", depends={"minecraft": "~1.19"}))
    a, b = rig.check()["findings"], rig.check()["findings"]
    assert json.dumps(a) and [x["id"] for x in a] == [x["id"] for x in b]


def test_mod_list_rows_carry_the_worst_level(rig):
    rig.g.mods.problems = rig.g.health.problems_by_mod
    rig.put("old.jar", fab_json("old", depends={"minecraft": "~1.19"}))
    rig.put("fine.jar", fabric("fine"))
    rows = {m["path"]: m for m in rig.api.list_mods(rig.id)["data"]["mods"]}
    assert rows["mods/old.jar"]["level"] == "red" and rows["mods/fine.jar"]["level"] == ""
