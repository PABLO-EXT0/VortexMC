"""Repair against a fake Mojang, config reset/restore, crash parsing, and the M9 security helpers."""
import hashlib
import json
import struct
import time
import zipfile

import pytest

from healthfx import Rig, fabric, jar  # noqa: F401
from vortexmc.core.errors import ValidationError
from vortexmc.core.events import EventBus
from vortexmc.core.security import open_jar, risky_jvm_args, safe_join
from vortexmc.core.tasks import Task
from vortexmc.services import mojang as mojang_mod
from vortexmc.services.crash import parse_text
from vortexmc.services.health_ranges import matches, maven_match, semver_match
from vortexmc.services.modmeta import read_mod


def sha(b):
    return hashlib.sha1(b).hexdigest()


def test_risky_jvm_args():
    out = risky_jvm_args(["-Xmx2G", "-javaagent:a.jar", "-Dlog4j.configurationFile=http://x/y.xml", "-XX:+UseG1GC"])
    assert {o["arg"] for o in out} == {"-javaagent:a.jar", "-Dlog4j.configurationFile=http://x/y.xml"}
    assert all(o["level"] in ("red", "amber") and o["reason"] for o in out)


@pytest.mark.parametrize("bad", ["../x", "/etc/passwd", "a/../../b", "C:/x", "..\\x"])
def test_safe_join_refuses_escapes(tmp_path, bad):
    with pytest.raises(ValidationError):
        safe_join(tmp_path, bad)
    assert safe_join(tmp_path, "a/b.txt") == (tmp_path / "a" / "b.txt").resolve()


def test_open_jar_refuses_huge_and_corrupt_archives(tmp_path):
    bad = tmp_path / "bad.jar"
    bad.write_bytes(b"PK\x05\x06" + b"\xff" * 18)
    with pytest.raises(ValidationError):
        open_jar(bad)
    many = tmp_path / "many.jar"
    eocd = struct.pack("<4s4H2LH", b"PK\x05\x06", 0, 0, 60000, 60000, 1000, 0, 0)
    many.write_bytes(eocd)
    with pytest.raises(ValidationError):
        open_jar(many)
    (tmp_path / "x.jar").write_bytes(b"")
    with pytest.raises(ValidationError):
        open_jar(tmp_path / "x.jar")


def test_malicious_jar_is_read_safely(tmp_path):
    """A bomb member, traversal names and a nested jar full of junk: metadata is still read, nothing is extracted."""
    p = tmp_path / "evil.jar"
    with zipfile.ZipFile(p, "w", zipfile.ZIP_DEFLATED) as z:
        z.writestr("fabric.mod.json", json.dumps({"schemaVersion": 1, "id": "evil", "version": "1"}))
        z.writestr("../../escape.txt", "x")
        z.writestr("/abs/evil.class", "x")
        z.writestr("bomb.bin", b"\0" * (64 * 1024 * 1024))
        z.writestr("META-INF/jars/nested.jar", b"not a jar at all")
    t = time.time()
    meta = read_mod(p)
    assert time.time() - t < 3 and meta["variants"]["fabric"]["id"] == "evil"
    assert not (tmp_path.parent / "escape.txt").exists() and not (tmp_path / "escape.txt").exists()


def test_a_malicious_jar_in_an_instance_does_not_break_the_check(ctx):
    r = Rig(ctx)
    p = r.dir / "evil.jar"
    with zipfile.ZipFile(p, "w", zipfile.ZIP_DEFLATED) as z:
        z.writestr("fabric.mod.json", "{" * 100000)
        z.writestr("../x", "x")
    r.put("ok.jar", fabric("ok"))
    report = r.check()
    assert report["mods"] == 2


# --- ranges ---
@pytest.mark.parametrize("spec,v,want", [(">=1.21", "1.21.1", True), ("~1.20", "1.21", False), ("1.21.x", "1.21.4", True),
                                         ("^1.2", "2.0", False), ([">=2", "1.x"], "1.5", True), (">=1.0", "24w14a", None),
                                         ("${v}", "1.21", None), (">=1 <2", "1.5", True)])
def test_semver(spec, v, want):
    assert semver_match(spec, v) is want


@pytest.mark.parametrize("spec,v,want", [("[47,)", "47.2.0", True), ("[1.20.1,1.21)", "1.21", False), ("[1.2.3]", "1.2.3", True),
                                         ("(,2.0]", "2.0", True), ("[1,2),[5,)", "3", False), ("[a,)", "1", None)])
def test_maven(spec, v, want):
    assert maven_match(spec, v) is want
    assert matches("forge", spec, v) is want


# --- crash parsing ---
def test_crash_parse_finds_suspects_and_java_hint():
    text = ("---- Minecraft Crash Report ----\nDescription: Initializing game\n\n"
            "java.lang.NullPointerException: x at /home/bob/mods\n\nSuspected Mods: \n\tBad Mod (badmod)\n")
    out = parse_text(text, 1)
    assert out["culprits"] == ["badmod"] and out["signature"] and "bob" not in out["summary"]
    hint = parse_text("java.lang.UnsupportedClassVersionError: x has been compiled by a more recent version (class file version 65.0)", 1)
    assert "Java 21" in hint["hint"]
    assert parse_text("", 3)["summary"] == "exit code 3"


# --- repair + config ---
def test_local_state_is_quiet_when_nothing_is_installed(ctx):
    r = Rig(ctx, loader="", loader_version="")
    assert r.g.repair.local_state(r.g.instances.get(r.id))["problems"] == []


def test_reset_config_backs_up_and_restore_brings_it_back(ctx):
    r = Rig(ctx)
    cfg = r.g.instances.game_dir(r.id) / "config"
    cfg.mkdir(parents=True)
    (cfg / "a.toml").write_text("keep=1")
    res = r.api.reset_instance_config(r.id)["data"]
    assert not cfg.exists() and res["backup"]
    r.api.restore_instance_config(r.id, res["backup"])
    assert (cfg / "a.toml").read_text() == "keep=1"
    assert r.api.restore_instance_config(r.id, "../x.zip")["ok"] is False


def test_repair_downloads_only_the_bad_files(ctx, server, monkeypatch):
    monkeypatch.setattr(mojang_mod, "RESOURCES_URL", server.base + "/res")
    r = Rig(ctx, loader="", loader_version="")
    m = r.g.mojang
    client, lib, asset = b"client-jar", b"lib-jar", b"asset-data"
    index = json.dumps({"objects": {"a.png": {"hash": sha(asset), "size": len(asset)}}}).encode()
    meta = {"id": "1.21.1", "mainClass": "M", "assets": "x", "assetIndex": {"id": "x", "url": server.base + "/idx.json", "sha1": sha(index), "size": len(index)},
            "downloads": {"client": {"url": server.base + "/client.jar", "sha1": sha(client), "size": len(client)}},
            "libraries": [{"name": "a:b:1", "downloads": {"artifact": {"path": "a/b/1/b-1.jar", "url": server.base + "/lib.jar",
                                                                       "sha1": sha(lib), "size": len(lib)}}}]}
    server.files.update({"/idx.json": index, "/client.jar": client, "/lib.jar": lib, f"/res/{sha(asset)[:2]}/{sha(asset)}": asset})
    monkeypatch.setattr(m, "meta", lambda v: meta)
    (m.version_dir("1.21.1")).mkdir(parents=True, exist_ok=True)
    task = Task("t", EventBus())
    first = r.g.repair.verify(r.id, task)
    assert first["repaired"] >= 3
    server.hits.clear()
    again = r.g.repair.verify(r.id, Task("t", EventBus()))
    assert again["repaired"] == 0 and "/lib.jar" not in server.hits
    libfile = m.libraries_dir / "a/b/1/b-1.jar"
    libfile.write_bytes(b"corrupt!")
    fixed = r.g.repair.verify(r.id, Task("t", EventBus()))
    assert fixed["repaired"] == 1 and libfile.read_bytes() == lib and server.hits.get("/client.jar", 0) == 0


def test_repair_refuses_while_running(ctx):
    r = Rig(ctx, loader="", loader_version="")
    r.g.repair.is_active = lambda i: True
    with pytest.raises(ValidationError):
        r.g.repair.verify(r.id, Task("t", EventBus()))
