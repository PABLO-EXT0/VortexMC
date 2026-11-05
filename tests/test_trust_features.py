"""M17: safe mode, provenance (hash drift), file verification and importing an instance zip."""
import hashlib
import io
import json
import zipfile
from pathlib import Path

import pytest

from vortexmc.core.audit import AuditLog
from vortexmc.core.errors import NotFoundError, ValidationError
from vortexmc.core.paths import Paths
from vortexmc.core.tasks import Task
from vortexmc.services.content_store import ContentStore
from vortexmc.services.instance_import import InstanceImport, find_layout, parse_cfg
from vortexmc.services.instances import Instances
from vortexmc.services.provenance import Provenance
from vortexmc.services.safe_mode import SafeMode


@pytest.fixture
def rig(tmp_path):
    paths = Paths(tmp_path / "home")
    paths.ensure()
    instances = Instances(paths.instances_dir)
    inst = instances.create("T", "1.21.1", loader="fabric", loader_version="0.16.9", memory_mb=8192)
    mods = instances.game_dir(inst["id"]) / "mods"
    mods.mkdir(parents=True, exist_ok=True)
    audit = AuditLog(paths.root / "audit.log")
    store = ContentStore(instances)
    return type("R", (), {"paths": paths, "instances": instances, "id": inst["id"], "mods": mods, "audit": audit, "store": store,
                          "safe": SafeMode(instances, audit), "prov": Provenance(instances, store)})


def sha1(b):
    return hashlib.sha1(b).hexdigest()


# --- safe mode ---
def test_safe_mode_turns_mods_off_and_restores(rig):
    (rig.mods / "a.jar").write_bytes(b"A")
    (rig.mods / "b.jar").write_bytes(b"B")
    (rig.mods / "c.jar.disabled").write_bytes(b"C")   # already off by the player: stays off
    assert rig.safe.begin(rig.id)["disabled"] == 2 and rig.safe.active(rig.id)
    assert sorted(p.name for p in rig.mods.iterdir()) == ["a.jar.disabled", "b.jar.disabled", "c.jar.disabled"]
    assert rig.safe.restore(rig.id) == 2 and not rig.safe.active(rig.id)
    assert sorted(p.name for p in rig.mods.iterdir()) == ["a.jar", "b.jar", "c.jar.disabled"]
    assert (rig.mods / "a.jar").read_bytes() == b"A"


def test_safe_mode_survives_a_crash_between_begin_and_restore(rig):
    (rig.mods / "a.jar").write_bytes(b"A")
    rig.safe.begin(rig.id)
    fresh = SafeMode(rig.instances, rig.audit)       # a new launcher process finds the record
    fresh.recover_all()
    assert (rig.mods / "a.jar").read_bytes() == b"A" and not fresh.active(rig.id)


def test_safe_mode_twin_names_and_a_mod_added_meanwhile(rig):
    (rig.mods / "a.jar").write_bytes(b"A")
    (rig.mods / "a.jar.disabled").write_bytes(b"old")   # a twin already uses the usual suffix
    rig.safe.begin(rig.id)
    assert (rig.mods / "a.jar.disabled").read_bytes() == b"old" and not (rig.mods / "a.jar").exists()
    (rig.mods / "a.jar").write_bytes(b"NEW")             # the player drops the same name back while it runs
    rig.safe.restore(rig.id)
    assert (rig.mods / "a.jar").read_bytes() == b"NEW"   # never overwritten


def test_safe_mode_ignores_a_forged_record(rig, tmp_path):
    outside = tmp_path / "victim.txt"
    outside.write_text("keep")
    (rig.mods / "x.jar").write_bytes(b"X")
    record = rig.instances.game_dir(rig.id).parent / "safe_mode.json"
    record.write_text(json.dumps({"renamed": [["../../victim.txt", "../../victim.txt"], ["x.jar", "../x.jar"]]}))
    rig.safe.restore(rig.id)
    assert outside.read_text() == "keep" and (rig.mods / "x.jar").exists()


def test_safe_settings_cap_memory_and_drop_custom_java(rig):
    s = rig.safe.settings({"memory_mb": 16384, "jvm_args": "-Dx", "java_path": "/x/java"})
    assert s == {"jvm_args": "", "java_path": "", "memory_mb": 4096}
    assert rig.safe.settings({"memory_mb": 2048})["memory_mb"] == 2048


def test_safe_mode_refuses_horizon(rig):
    h = rig.instances.create("H", "1.21.1", kind="horizon")
    with pytest.raises(ValidationError):
        rig.safe.begin(h["id"])


# --- provenance / drift ---
def record(rig, name, body, source="modrinth", sha="auto"):
    (rig.mods / name).write_bytes(body)
    rig.store.record(rig.id, {f"mods/{name}": {"source": source, "project_id": name, "title": name, "size": len(body),
                                                "sha1": sha1(body) if sha == "auto" else sha}}, [])


def test_provenance_states(rig):
    record(rig, "good.jar", b"good")
    record(rig, "nohash.jar", b"nohash", sha=None)
    record(rig, "edited.jar", b"orig")
    (rig.mods / "edited.jar").write_bytes(b"EDIT")            # same hash gone, size changes
    record(rig, "swapped.jar", b"1234")
    (rig.mods / "swapped.jar").write_bytes(b"abcd")           # same size, different content: only the hash catches it
    record(rig, "gone.jar", b"gone")
    (rig.mods / "gone.jar").unlink()
    (rig.mods / "hand.jar").write_bytes(b"hand")              # never installed by VortexMC
    states = rig.prov.states(rig.id, ["mods/good.jar", "mods/nohash.jar", "mods/edited.jar", "mods/swapped.jar", "mods/gone.jar", "mods/hand.jar"])
    assert {k.split("/")[1]: v["state"] for k, v in states.items()} == {
        "good.jar": "verified", "nohash.jar": "unverified", "edited.jar": "modified", "swapped.jar": "modified", "gone.jar": "modified", "hand.jar": "manual"}
    assert states["mods/good.jar"]["source_name"] == "Modrinth" and states["mods/hand.jar"]["reason"]


def test_provenance_sees_a_disabled_mod_and_a_changed_file_after_caching(rig):
    record(rig, "m.jar", b"one")
    assert rig.prov.states(rig.id, ["mods/m.jar"])["mods/m.jar"]["state"] == "verified"
    (rig.mods / "m.jar").rename(rig.mods / "m.jar.disabled")
    assert rig.prov.states(rig.id, ["mods/m.jar"])["mods/m.jar"]["state"] == "verified"
    (rig.mods / "m.jar.disabled").write_bytes(b"two")
    assert rig.prov.states(rig.id, ["mods/m.jar"])["mods/m.jar"]["state"] == "modified"


def test_provenance_refuses_a_forged_path(rig):
    rig.store.record(rig.id, {"mods/../../../x.jar": {"source": "modrinth", "sha1": "a" * 40, "title": "x"}}, [])
    assert rig.prov.drift(rig.id)["modified_count"] == 1


def test_drift_summary(rig):
    record(rig, "a.jar", b"a")
    record(rig, "b.jar", b"b")
    (rig.mods / "b.jar").write_bytes(b"bb")
    d = rig.prov.drift(rig.id)
    assert d["checked"] == 2 and d["modified_count"] == 1 and d["modified"][0]["path"] == "mods/b.jar"


# --- importing an instance zip ---
class FakeMojang:
    def entry(self, version):
        if version == "9.9.9":
            raise ValidationError("Unknown Minecraft version")
        return {"id": version}


class FakeFiles:
    def __init__(self):
        self.items = {}

    def add(self, path: Path, handle="0123456789abcdef"):
        self.items[handle] = {"path": path, "name": path.name}
        return handle

    def drop(self, handle):
        self.items.pop(handle, None)

    def get(self, handle):
        if handle not in self.items:
            raise NotFoundError("gone")
        return self.items[handle]


def build_zip(path, entries):
    with zipfile.ZipFile(path, "w", zipfile.ZIP_DEFLATED) as z:
        for name, body in entries.items():
            z.writestr(name, body)
    return path


@pytest.fixture
def importer(rig, tmp_path):
    files = FakeFiles()
    imp = InstanceImport(rig.paths, rig.instances, FakeMojang(), files)
    imp.audit = rig.audit
    imp._files = files
    return imp


def put(importer, tmp_path, entries, name="x.zip"):
    return importer._files.add(build_zip(tmp_path / name, entries))


def run_install(importer, handle, **options):
    instance, run = importer.prepare_install(handle, {"name": "", "mc_version": "", **options})
    run(_task())
    return instance


def _task():
    from vortexmc.core.events import EventBus
    return Task("import", EventBus())


PRISM = {"mmc-pack.json": json.dumps({"components": [{"uid": "net.minecraft", "version": "1.21.1"}, {"uid": "net.fabricmc.fabric-loader", "version": "0.16.9"}]}),
         "instance.cfg": "name=Pack One\nOverrideJavaArgs=true\nJvmArgs=-Xss4M -javaagent:a.jar\nJavaPath=/evil/java\nPreLaunchCommand=run.sh\n",
         "minecraft/mods/a.jar": b"A", "minecraft/options.txt": "fov:70"}


def test_parse_cfg_and_layouts():
    assert parse_cfg("a=1\n# c\nb = two\n") == {"a": "1", "b": "two"}
    assert find_layout(["minecraft/mods/a.jar", "instance.cfg"])[0] == "minecraft"
    assert find_layout(["mods/a.jar", "options.txt"])[0] == ""


def test_review_shows_what_the_file_carries(importer, tmp_path):
    r = importer.review(put(importer, tmp_path, PRISM))
    assert r["kind"] == "instance" and r["name"] == "Pack One" and r["mc_version"] == "1.21.1" and r["loader"] == "fabric"
    assert r["hosts"] == [] and r["total_files"] == 2 and r["total_bytes"] > 0
    assert "-javaagent:a.jar" in r["jvm_args"] and any(a["level"] == "red" for a in r["args"])
    assert r["launch_commands"] and r["program_count"] == 0


def test_review_flags_programs_outside_mods(importer, tmp_path):
    r = importer.review(put(importer, tmp_path, {"mods/a.jar": b"A", "tools/setup.bat": b"x", "libs/helper.jar": b"J", "run.sh": b"x"}))
    assert sorted(r["programs"]) == ["libs/helper.jar", "run.sh", "tools/setup.bat"] and r["program_count"] == 3


def test_install_needs_programs_confirmed_and_a_version(importer, tmp_path):
    h = put(importer, tmp_path, {"mods/a.jar": b"A", "go.exe": b"x"})
    with pytest.raises(ValidationError) as e:
        importer.prepare_install(h, {"name": "n", "mc_version": "1.21.1"})
    assert e.value.details == {"needs": "accept_programs"}
    with pytest.raises(ValidationError) as e:
        importer.prepare_install(h, {"name": "n", "accept_programs": True})
    assert e.value.details == {"needs": "mc_version"}
    with pytest.raises(ValidationError):
        importer.prepare_install(h, {"name": "n", "accept_programs": True, "mc_version": "9.9.9"})


def test_install_unpacks_ignores_forged_provenance_and_withholds_args(importer, rig, tmp_path):
    forged = json.dumps({"files": {"mods/a.jar": {"source": "modrinth", "sha1": sha1(b"A"), "title": "Trusted!"}}})
    entries = {**PRISM, "content.json": forged, "minecraft/content.json": forged}
    instance = run_install(importer, put(importer, tmp_path, entries))
    game = rig.instances.game_dir(instance["id"])
    assert (game / "mods" / "a.jar").read_bytes() == b"A" and (game / "options.txt").is_file()
    assert rig.store.read(instance["id"]) == {}                       # nothing the file claimed became a record
    made = rig.instances.get(instance["id"])
    assert not made.get("jvm_args") and not made.get("java_path")      # args only with use_args; Java path never
    assert rig.prov.states(instance["id"], ["mods/a.jar"])["mods/a.jar"]["state"] == "manual"


def test_install_applies_args_only_when_ticked(importer, rig, tmp_path):
    instance = run_install(importer, put(importer, tmp_path, PRISM), use_args=True)
    assert "-Xss4M" in rig.instances.get(instance["id"])["jvm_args"]
    assert not rig.instances.get(instance["id"]).get("java_path")


@pytest.mark.parametrize("name", ["../evil.txt", "minecraft/../../evil.txt", "/abs.txt"])
def test_hostile_instance_zips_are_refused(importer, tmp_path, name):
    h = put(importer, tmp_path, {"mods/a.jar": b"A", name: b"x"})
    with pytest.raises(ValidationError):
        importer.review(h)


def test_vortex_internal_folder_is_refused(importer, tmp_path):
    with pytest.raises(ValidationError):
        importer.review(put(importer, tmp_path, {"mods/a.jar": b"A", ".vortex/content.json": b"{}"}))


def test_oversize_instance_zip_is_refused(importer, tmp_path, monkeypatch):
    monkeypatch.setattr("vortexmc.services.instance_import.MAX_TOTAL", 1000)
    with pytest.raises(ValidationError):
        importer.review(put(importer, tmp_path, {"mods/a.jar": b"\0" * 5000}))


def test_not_a_zip_and_unknown_handle(importer, tmp_path):
    bad = tmp_path / "bad.zip"
    bad.write_bytes(b"not a zip")
    with pytest.raises(ValidationError):
        importer.review(importer._files.add(bad, "fedcba9876543210"))
    with pytest.raises(NotFoundError):
        importer.review("0000000000000000")


# --- Verify files ---
class StubRepair:
    def __init__(self, damaged):
        self.damaged = damaged

    def check_files(self, instance_id, task):
        return {"installed": True, "checked": 10, "damaged": self.damaged, "damaged_count": len(self.damaged)}


def test_verify_report_combines_files_and_mod_drift_and_is_kept(rig):
    from vortexmc.services.verify import Verifier
    record(rig, "a.jar", b"a")
    v = Verifier(rig.instances, StubRepair([]), rig.prov, rig.audit)
    assert v.last(rig.id) is None
    assert v.run(rig.id, _task())["ok"] is True
    (rig.mods / "a.jar").write_bytes(b"changed")
    bad = Verifier(rig.instances, StubRepair([{"name": "libs/x.jar", "kind": "library", "reason": "hash"}]), rig.prov, rig.audit).run(rig.id, _task())
    assert bad["ok"] is False and bad["files"]["damaged_count"] == 1 and bad["mods"]["modified_count"] == 1
    assert v.last(rig.id)["mods"]["modified_count"] == 1                      # what the page reads later
    assert [e["action"] for e in rig.audit.tail(5)].count("verify") == 2


def test_verify_never_changes_files(rig):
    from vortexmc.services.verify import Verifier
    record(rig, "a.jar", b"a")
    (rig.mods / "a.jar").write_bytes(b"changed")
    Verifier(rig.instances, StubRepair([]), rig.prov).run(rig.id, _task())
    assert (rig.mods / "a.jar").read_bytes() == b"changed"
