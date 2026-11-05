import hashlib
import io
import os
import sys
import tarfile
import zipfile

import pytest

from vortexmc.core.aioloop import BackgroundLoop
from vortexmc.core.errors import ValidationError, VortexError
from vortexmc.core.paths import Paths
from vortexmc.services import java as mod
from vortexmc.services.downloader import Downloader
from vortexmc.services.java import JavaManager, find_java, needs_x64, safe_extract
from vortexmc.services.java_detect import major_of



def fake_tar(version="21.0.13"):
    script = f"#!/bin/sh\ncat >&2 <<EOF\n    java.version = {version}\n    os.arch = {mod.host_arch()}\n    java.vendor = Fake\nEOF\n".encode()
    buf = io.BytesIO()
    with tarfile.open(fileobj=buf, mode="w:gz") as t:
        info = tarfile.TarInfo("jdk-21-jre/bin/java")
        info.size, info.mode = len(script), 0o755
        t.addfile(info, io.BytesIO(script))
    return buf.getvalue()


def release(server, body, name="OpenJDK21U-jre.tar.gz"):
    server.files["/" + name] = body
    return [{"release_name": "jdk-21.0.13+9", "binary": {"package": {
        "link": server.base + "/" + name, "name": name, "size": len(body),
        "checksum": hashlib.sha256(body).hexdigest()}}}]


@pytest.fixture
def jm(tmp_path, monkeypatch, server):
    import json
    monkeypatch.setattr(mod, "ADOPTIUM", server.base + "/v3")
    monkeypatch.setattr(mod, "system_candidates", lambda: [])
    p = Paths(tmp_path / "h")
    p.ensure()
    m = JavaManager(p, Downloader(BackgroundLoop(), lambda: 2))
    m.publish = lambda rel: server.files.__setitem__("/v3/assets/latest/21/hotspot", json.dumps(rel).encode())
    return m


def test_major_of():
    assert [major_of(v) for v in ("1.8.0_392", "21.0.5", "25", "17-ea", "junk")] == [8, 21, 25, 17, None]


@pytest.mark.skipif(sys.platform == "win32", reason="uses a shell script as java")
def test_install_list_find_remove(jm, server):
    jm.publish(release(server, fake_tar()))
    info = jm.ensure(21, {}, None, (0, 1))
    assert info["major"] == 21 and info["managed"] and os.access(info["path"], os.X_OK)
    assert [j["id"] for j in jm.list()] == [info["id"]]
    assert jm.find(21, mod.host_arch())["id"] == info["id"]
    hits = server.hits.get("/OpenJDK21U-jre.tar.gz")
    jm.ensure(21, {}, None, (0, 1))
    assert server.hits["/OpenJDK21U-jre.tar.gz"] == hits  # no second download
    assert not [p for p in jm.paths.tmp_dir.rglob("*") if p.is_file()]   # the staging folder itself may stay
    jm.remove(info["id"])
    assert jm.list() == []


def test_wrong_checksum_never_installs(jm, server):
    rel = release(server, fake_tar())
    rel[0]["binary"]["package"]["checksum"] = "0" * 64
    jm.publish(rel)
    with pytest.raises(VortexError, match="checksum"):
        jm.install(21)
    assert jm.managed() == []


def test_no_build_is_readable(jm):
    with pytest.raises(VortexError, match="no Java 21 build"):
        jm.install(21)


def test_bad_adoptium_shape(jm):
    jm.publish([{"binary": {}}])
    with pytest.raises(VortexError, match="unexpected"):
        jm.install(21)


@pytest.mark.skipif(sys.platform == "win32", reason="uses a shell script as java")
def test_java_that_does_not_run_is_removed(jm, server):
    buf = io.BytesIO()
    with tarfile.open(fileobj=buf, mode="w:gz") as t:
        info = tarfile.TarInfo("j/README")
        info.size = 1
        t.addfile(info, io.BytesIO(b"x"))
    jm.publish(release(server, buf.getvalue()))
    with pytest.raises(VortexError, match="does not run"):
        jm.install(21)
    assert not (jm.paths.runtimes_dir / f"temurin-21-{mod.host_arch()}").exists()


def test_extract_refuses_traversal(tmp_path):
    z = tmp_path / "a.zip"
    with zipfile.ZipFile(z, "w") as f:
        f.writestr("../../evil", "x")
    dest = tmp_path / "d"
    dest.mkdir()
    with pytest.raises(ValidationError, match="unsafe"):
        safe_extract(z, dest)
    assert not (tmp_path / "evil").exists()


def test_find_java_prefers_shallowest(tmp_path):
    for sub in ("a/b/c/bin", "x/bin"):
        (tmp_path / sub).mkdir(parents=True)
        (tmp_path / sub / mod.EXE).write_text("")
    assert find_java(tmp_path).parent.parent.name == "x"


def test_needs_x64(monkeypatch):
    monkeypatch.setattr(mod, "host_arch", lambda: "aarch64")
    monkeypatch.setattr(mod.sys, "platform", "darwin")
    assert needs_x64({"libraries": [{"name": "org.lwjgl:lwjgl:2"}]})
    assert not needs_x64({"libraries": [{"name": "org.lwjgl:lwjgl:3:natives-macos-arm64"}]})
    monkeypatch.setattr(mod.sys, "platform", "linux")
    assert not needs_x64({"libraries": []})
