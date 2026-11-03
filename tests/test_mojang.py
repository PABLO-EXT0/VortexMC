import hashlib
import json
import zipfile

import pytest

from vortexmc.core.aioloop import BackgroundLoop
from vortexmc.core.errors import NetworkError, NotFoundError, ValidationError, VortexError
from vortexmc.core.fsutil import inside
from vortexmc.core.paths import Paths
from vortexmc.services import mojang as mod
from vortexmc.services.downloader import Downloader
from vortexmc.services.mojang import Mojang, maven_path
from vortexmc.services.mojang_rules import OsInfo, allowed, expand_args

LINUX = OsInfo("linux", "x86_64", "6.1.0")
WIN_NEW = OsInfo("windows", "x86_64", "10.0.22631")
WIN_OLD = OsInfo("windows", "x86_64", "10.0.16299")
MAC = OsInfo("osx", "arm64", "14.5")

# Shapes copied from Mojang's 26.4-snapshot-7.json
ZGC = {"rules": [{"action": "allow", "os": {"name": "osx"}}, {"action": "allow", "os": {"name": "linux"}},
                 {"action": "allow", "os": {"name": "windows", "versionRange": {"min": "10.0.17134"}}}],
       "value": "-XX:+UseZGC"}
G1 = {"rules": [{"action": "allow", "os": {"name": "windows", "versionRange": {"max": "10.0.17134"}}}],
      "value": "-XX:+UseG1GC"}


@pytest.mark.parametrize("os,expected", [(LINUX, ["-XX:+UseZGC"]), (MAC, ["-XX:+UseZGC"]),
                                         (WIN_NEW, ["-XX:+UseZGC"]), (WIN_OLD, ["-XX:+UseG1GC"]),
                                         (OsInfo("windows", "x86_64", "10.0.17134"), ["-XX:+UseZGC"])])
def test_version_range_picks_one_gc(os, expected):
    assert expand_args([ZGC, G1], os) == expected


def test_rule_basics():
    assert allowed(None, LINUX) and allowed([], LINUX)
    assert not allowed([{"action": "allow", "os": {"name": "osx"}}], LINUX)
    assert allowed([{"action": "allow"}, {"action": "disallow", "os": {"name": "osx"}}], LINUX)
    assert not allowed([{"action": "allow"}, {"action": "disallow", "os": {"name": "osx"}}], MAC)
    assert not allowed([{"action": "allow", "os": {"arch": "x86"}}], LINUX)
    assert allowed([{"action": "allow", "os": {"version": "^10\\."}}], WIN_NEW)
    assert not allowed([{"action": "allow", "os": {"version": "("}}], WIN_NEW)


def test_features_and_multi_value():
    args = ["--a", {"rules": [{"action": "allow", "features": {"has_custom_resolution": True}}],
                    "value": ["--width", "1"]}]
    assert expand_args(args, LINUX) == ["--a"]
    assert expand_args(args, LINUX, {"has_custom_resolution": True}) == ["--a", "--width", "1"]


def test_maven_path():
    assert maven_path("org.ow2.asm:asm:9.6") == "org/ow2/asm/asm/9.6/asm-9.6.jar"
    assert maven_path("a.b:c:1:natives-linux") == "a/b/c/1/c-1-natives-linux.jar"


@pytest.mark.parametrize("bad", ["../x", "/etc/passwd", "a/../../b", "C:/x", "..\\x"])
def test_inside_refuses_escapes(tmp_path, bad):
    with pytest.raises(ValidationError):
        inside(tmp_path, bad)


def make(tmp_path, os=LINUX):
    paths = Paths(tmp_path / "home")
    paths.ensure()
    return Mojang(paths, Downloader(BackgroundLoop(), lambda: 4), os)


def lib(name, path, url="http://x/l.jar", **kw):
    return {"name": name, "downloads": {"artifact": {"path": path, "url": url, "sha1": "a" * 40, "size": 1}}, **kw}


def test_modern_libraries_follow_rules(tmp_path):
    meta = {"libraries": [
        lib("a:b:1", "a/b.jar"),
        lib("org.lwjgl:lwjgl:3:natives-linux", "n/l.jar", rules=[{"action": "allow", "os": {"name": "linux"}}]),
        lib("org.lwjgl:lwjgl:3:natives-macos", "n/m.jar", rules=[{"action": "allow", "os": {"name": "osx"}}]),
    ]}
    libs = make(tmp_path).libraries(meta)
    assert [p.name for p in libs.classpath] == ["b.jar", "l.jar"] and libs.natives == []


def test_legacy_natives_are_not_on_classpath(tmp_path):
    cls = {"natives-linux": {"path": "n/lin.jar", "url": "http://x/n", "sha1": "b" * 40, "size": 1}}
    meta = {"libraries": [{"name": "org.lwjgl.lwjgl:lwjgl-platform:2.9", "natives": {"linux": "natives-linux"},
                           "extract": {"exclude": ["META-INF/"]}, "downloads": {"classifiers": cls}}]}
    libs = make(tmp_path).libraries(meta)
    assert libs.classpath == [] and len(libs.items) == 1
    assert libs.natives[0][0].name == "lin.jar" and libs.natives[0][1] == ["META-INF/"]


def test_bad_library_path_is_refused(tmp_path):
    with pytest.raises(ValidationError):
        make(tmp_path).libraries({"libraries": [lib("x:y:1", "../../evil.jar")]})


def test_malformed_library_is_readable(tmp_path):
    with pytest.raises(VortexError, match="damaged"):
        make(tmp_path).libraries({"id": "1", "libraries": [{"name": "x", "downloads": {"artifact": {"path": 1}}}]})


def test_natives_extraction_skips_excluded_and_unsafe(tmp_path):
    m = make(tmp_path)
    jar = tmp_path / "n.jar"
    with zipfile.ZipFile(jar, "w") as z:
        z.writestr("liblwjgl.so", "so")
        z.writestr("META-INF/MANIFEST.MF", "x")
    root = m.extract_natives("1.8", [(jar, ["META-INF/"])])
    assert (root / "liblwjgl.so").read_text() == "so" and (root / "java" / "liblwjgl.so").exists()
    assert not (root / "META-INF").exists()
    with zipfile.ZipFile(jar, "w") as z:
        z.writestr("../evil.so", "x")
    with pytest.raises(ValidationError):
        m.extract_natives("1.9", [(jar, [])])


def manifest(server, versions):
    body = json.dumps({"latest": {"release": "1"}, "versions": versions}).encode()
    server.files["/manifest.json"] = body


def test_manifest_cache_and_offline_fallback(tmp_path, server, monkeypatch):
    monkeypatch.setattr(mod, "MANIFEST_URL", server.base + "/manifest.json")
    manifest(server, [{"id": "1", "type": "release", "url": "http://x", "releaseTime": "t"}])
    m = make(tmp_path)
    assert m.list_versions()["versions"][0]["id"] == "1"
    m.list_versions()
    assert server.hits["/manifest.json"] == 1
    server.files.clear()
    out = m.list_versions(refresh=True)
    assert out["stale"] is True and out["versions"]


def test_no_manifest_at_all_is_readable(tmp_path, server, monkeypatch):
    monkeypatch.setattr(mod, "MANIFEST_URL", server.base + "/nope")
    with pytest.raises(NetworkError, match="Could not reach"):
        make(tmp_path).list_versions()


def test_bad_manifest_json_is_readable(tmp_path, server, monkeypatch):
    monkeypatch.setattr(mod, "MANIFEST_URL", server.base + "/manifest.json")
    server.files["/manifest.json"] = b"<html>"
    with pytest.raises(NetworkError, match="invalid data"):
        make(tmp_path).list_versions()


def test_version_meta_hash_checked_and_redownloaded(tmp_path, server, monkeypatch):
    monkeypatch.setattr(mod, "MANIFEST_URL", server.base + "/manifest.json")
    body = json.dumps({"id": "1", "mainClass": "M"}).encode()
    server.files["/1.json"] = body
    manifest(server, [{"id": "1", "url": server.base + "/1.json", "sha1": hashlib.sha1(body).hexdigest()}])
    m = make(tmp_path)
    assert m.meta("1")["mainClass"] == "M"
    m.meta("1")
    assert server.hits["/1.json"] == 1
    (m.version_dir("1") / "1.json").write_text('{"id":"tampered"}')
    assert m.meta("1")["mainClass"] == "M"
    assert server.hits["/1.json"] == 2
    with pytest.raises(NotFoundError):
        m.meta("2")
