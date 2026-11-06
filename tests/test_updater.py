"""Self-update: signature, version, hash and redirect rules. All network is a MockTransport; nothing leaves the machine."""
import base64
import hashlib
import json
import os

import httpx
import pytest
from cryptography.hazmat.primitives import serialization
from cryptography.hazmat.primitives.asymmetric.ed25519 import Ed25519PrivateKey

from vortexmc.core.errors import ValidationError
from vortexmc.core.events import EventBus
from vortexmc.core.tasks import Task
from vortexmc.services import update_apply
from vortexmc.services.update_fetch import Fetcher
from vortexmc.services.update_manifest import UpdateError, is_newer, parse_manifest, parse_version
from vortexmc.services.updater import Updater

REPO = "pablo/vortexmc"
KEY = Ed25519PrivateKey.generate()
PUB = base64.b64encode(KEY.public_key().public_bytes(serialization.Encoding.Raw, serialization.PublicFormat.Raw)).decode()
PAYLOAD = b"#!/bin/sh\necho new version\n"


def manifest(version="0.2.0", payload=PAYLOAD, **over):
    asset = {"name": f"VortexMC-{version}-x86_64.AppImage", "kind": "appimage", "size": len(payload),
             "sha256": hashlib.sha256(payload).hexdigest()}
    asset.update(over.pop("asset", {}))
    doc = {"format": "vortexmc-update", "version": version, "released": "2026-11-20", "notes": "Fixes.",
           "assets": {"linux-x64": asset}, **over}
    return json.dumps(doc).encode()


def sign(data, key=KEY):
    return base64.b64encode(key.sign(data))


class Site:
    """Stands in for github.com. Routes by path; `extra` adds redirects and bodies."""

    def __init__(self, man, sig=None, payload=PAYLOAD, version="0.2.0"):
        self.man, self.sig, self.payload, self.version = man, sig if sig is not None else sign(man), payload, version
        self.hits = []

    def __call__(self, request: httpx.Request) -> httpx.Response:
        self.hits.append(str(request.url))
        path = request.url.path
        if request.url.host == "github.com" and path.endswith("/update.json"):
            return httpx.Response(200, content=self.man)
        if request.url.host == "github.com" and path.endswith("/update.json.sig"):
            return httpx.Response(200, content=self.sig)
        if request.url.host == "github.com" and "/releases/download/" in path:
            return httpx.Response(302, headers={"location": "https://release-assets.githubusercontent.com/blob/1"})
        if request.url.host == "release-assets.githubusercontent.com":
            return httpx.Response(200, content=self.payload)
        return httpx.Response(404)


def make(tmp_path, site, **kw):
    kw.setdefault("platform", "linux-x64")
    return Updater(tmp_path / "updates", EventBus(), identity=lambda: (REPO, PUB),
                   fetcher=Fetcher(httpx.MockTransport(site)), version="0.1.0", **kw), site


def task():
    return Task("t", EventBus())


# --- manifest ---------------------------------------------------------------
def test_versions():
    assert parse_version("1.2.3") and parse_version("1.2") is None and parse_version("v1.2.3") is None
    assert is_newer("0.2.0", "0.1.9") and not is_newer("0.1.0", "0.1.0") and not is_newer("0.0.9", "0.1.0")
    assert is_newer("0.1.0", "0.1.0-rc1") and not is_newer("0.1.0-rc1", "0.1.0")


def test_signature_must_match_and_cover_every_byte():
    data = manifest()
    assert parse_manifest(data, PUB, sign(data))["version"] == "0.2.0"
    with pytest.raises(UpdateError, match="not signed"):
        parse_manifest(data + b" ", PUB, sign(data))
    other = Ed25519PrivateKey.generate()
    with pytest.raises(UpdateError, match="not signed"):
        parse_manifest(data, PUB, sign(data, other))
    with pytest.raises(UpdateError, match="malformed"):
        parse_manifest(data, PUB, b"not base64!!")


@pytest.mark.parametrize("asset", [{"name": "../evil.AppImage"}, {"name": "a/b.AppImage"}, {"name": "x.exe"},
                                   {"sha256": "abc"}, {"size": 0}, {"size": 10 ** 12}, {"kind": "installer"}])
def test_bad_asset_fields_are_refused_even_when_signed(asset):
    data = manifest(asset=asset)
    with pytest.raises(UpdateError):
        parse_manifest(data, PUB, sign(data))


def test_unknown_platforms_are_ignored_and_notes_are_cleaned():
    doc = json.loads(manifest(notes="Hi\x00 there"))
    doc["assets"]["plan9-x64"] = {"name": "x"}
    data = json.dumps(doc).encode()
    m = parse_manifest(data, PUB, sign(data))
    assert list(m["assets"]) == ["linux-x64"] and m["notes"] == "Hi there"


# --- check --------------------------------------------------------------------
def test_check_reports_available_and_emits_event(tmp_path):
    up, site = make(tmp_path, Site(manifest()))
    seen = []
    up.bus.subscribe(lambda n, d: seen.append(d), "update")
    s = up.check(force=True)
    assert s["state"] == "available" and s["latest"] == "0.2.0" and s["can_install"]
    assert s["asset"] == {"name": "VortexMC-0.2.0-x86_64.AppImage", "size": len(PAYLOAD), "kind": "appimage"}
    assert seen and seen[0]["latest"] == "0.2.0"
    assert up.status()["state"] == "available"          # remembered without the network
    assert all(u.startswith("https://github.com/pablo/vortexmc/releases/latest/download/") for u in site.hits)


def test_current_and_older_versions_are_not_offered(tmp_path):
    assert make(tmp_path, Site(manifest("0.1.0")))[0].check(force=True)["state"] == "current"
    assert make(tmp_path, Site(manifest("0.0.5")))[0].check(force=True)["state"] == "current"


def test_forged_or_broken_manifest_is_an_error_state_not_an_update(tmp_path):
    data = manifest()
    up, _ = make(tmp_path, Site(data, sig=sign(data, Ed25519PrivateKey.generate())))
    s = up.check(force=True)
    assert s["state"] == "error" and "not signed" in s["message"] and not s["can_install"]


def test_unconfigured_never_touches_the_network(tmp_path):
    site = Site(manifest())
    up = Updater(tmp_path / "u", EventBus(), identity=lambda: ("", ""), fetcher=Fetcher(httpx.MockTransport(site)))
    assert up.check(force=True)["state"] == "unconfigured" and site.hits == []
    up2 = Updater(tmp_path / "u", EventBus(), identity=lambda: ("not a repo", PUB))
    assert up2.status()["state"] == "unconfigured"


def test_automatic_checks_are_throttled_and_survive_restarts(tmp_path):
    clock = [1000.0]
    up, site = make(tmp_path, Site(manifest()), now=lambda: clock[0])
    up.check()
    n = len(site.hits)
    clock[0] += 60
    up.check()
    assert len(site.hits) == n                       # within 6 hours: cached
    up2, _ = make(tmp_path, site, now=lambda: clock[0])
    assert up2.status()["state"] == "available"      # state file read back
    clock[0] += 7 * 3600
    up.check()
    assert len(site.hits) > n


def test_available_state_is_judged_against_the_running_version(tmp_path):
    up, _ = make(tmp_path, Site(manifest()))
    up.check(force=True)
    up.version = "0.2.0"                              # the player updated meanwhile
    assert up.status()["state"] == "current"


def test_no_download_for_this_platform(tmp_path):
    up, _ = make(tmp_path, Site(manifest()), platform="windows-x64")
    s = up.check(force=True)
    assert s["state"] == "available" and not s["can_install"] and s["asset"] is None


# --- download rules -----------------------------------------------------------
def test_redirects_must_stay_on_the_allowlist():
    def evil(request):
        return httpx.Response(302, headers={"location": "https://evil.example/x"})
    with pytest.raises(UpdateError, match="not allowed"):
        Fetcher(httpx.MockTransport(evil)).get("https://github.com/a/b/releases/latest/download/update.json", 1000)

    def downgrade(request):
        return httpx.Response(302, headers={"location": "http://github.com/x"})
    with pytest.raises(UpdateError, match="not allowed"):
        Fetcher(httpx.MockTransport(downgrade)).get("https://github.com/a", 1000)

    def loop(request):
        return httpx.Response(302, headers={"location": "https://github.com/again"})
    with pytest.raises(UpdateError, match="too many"):
        Fetcher(httpx.MockTransport(loop)).get("https://github.com/a", 1000)


def test_oversize_and_missing_downloads_are_refused(tmp_path):
    big = Fetcher(httpx.MockTransport(lambda r: httpx.Response(200, content=b"x" * 100)))
    with pytest.raises(UpdateError, match="larger"):
        big.get("https://github.com/a", 10)
    dest = tmp_path / "f"
    with pytest.raises(UpdateError, match="larger"):
        big.get("https://github.com/a", 10, dest=dest)
    assert not dest.exists()
    with pytest.raises(UpdateError, match="No update"):
        Fetcher(httpx.MockTransport(lambda r: httpx.Response(404))).get("https://github.com/a", 10)


def test_no_credentials_or_cookies_are_sent(tmp_path):
    up, site = make(tmp_path, Site(manifest()))
    seen = []
    inner = Fetcher(httpx.MockTransport(lambda r: (seen.append(r.headers), site(r))[1]))
    up._fetch = inner
    up.check(force=True)
    assert seen and all("authorization" not in h and "cookie" not in h and h["user-agent"].startswith("VortexMC/") for h in seen)


# --- install ------------------------------------------------------------------
def appimage(tmp_path, monkeypatch):
    target = tmp_path / "VortexMC.AppImage"
    target.write_bytes(b"old")
    monkeypatch.setenv("APPIMAGE", str(target))
    return target


def test_install_verifies_then_replaces_the_appimage_atomically(tmp_path, monkeypatch):
    target = appimage(tmp_path, monkeypatch)
    up, site = make(tmp_path, Site(manifest()))
    result = up.install(task())
    assert result == {"result": "replaced", "path": str(target), "version": "0.2.0"}
    assert target.read_bytes() == PAYLOAD and os.access(target, os.X_OK)
    assert not list((tmp_path / "updates").glob("stage-*")) and not list(tmp_path.glob("*.update"))
    assert any("/releases/download/v0.2.0/VortexMC-0.2.0-x86_64.AppImage" in h for h in site.hits)


def test_tampered_download_is_deleted_and_nothing_is_replaced(tmp_path, monkeypatch):
    target = appimage(tmp_path, monkeypatch)
    up, _ = make(tmp_path, Site(manifest(), payload=b"X" * len(PAYLOAD)))     # right size, wrong bytes
    with pytest.raises(UpdateError, match="does not match"):
        up.install(task())
    assert target.read_bytes() == b"old" and not list((tmp_path / "updates").glob("stage-*"))
    up, _ = make(tmp_path, Site(manifest(), payload=PAYLOAD + b"!"))           # wrong size
    with pytest.raises(UpdateError):
        up.install(task())
    assert target.read_bytes() == b"old"


def test_downgrade_and_same_version_are_refused_even_with_a_valid_signature(tmp_path, monkeypatch):
    appimage(tmp_path, monkeypatch)
    for v in ("0.1.0", "0.0.9"):
        up, _ = make(tmp_path, Site(manifest(v)))
        with pytest.raises(UpdateError, match="older version"):
            up.install(task())


def test_install_waits_while_a_game_runs_and_without_a_matching_asset(tmp_path, monkeypatch):
    appimage(tmp_path, monkeypatch)
    up, _ = make(tmp_path, Site(manifest()), busy=lambda: True)
    with pytest.raises(ValidationError, match="Close the game"):
        up.install(task())
    up, _ = make(tmp_path, Site(manifest()), platform="windows-x64")
    with pytest.raises(UpdateError, match="no download"):
        up.install(task())


def test_without_an_appimage_the_file_is_kept_and_reported(tmp_path, monkeypatch):
    monkeypatch.delenv("APPIMAGE", raising=False)
    up, _ = make(tmp_path, Site(manifest()))
    result = up.install(task())
    assert result["result"] == "downloaded" and (tmp_path / "updates").as_posix() in result["path"]
    assert open(result["path"], "rb").read() == PAYLOAD


def test_cancel_cleans_up(tmp_path, monkeypatch):
    from vortexmc.core.errors import TaskCancelled
    appimage(tmp_path, monkeypatch)
    up, _ = make(tmp_path, Site(manifest()))
    t = task()
    t._cancel.set()
    with pytest.raises(TaskCancelled):
        up.install(t)
    assert not list((tmp_path / "updates").glob("stage-*"))


def test_windows_installer_runs_with_an_argument_list(tmp_path, monkeypatch):
    calls = []
    monkeypatch.setattr(update_apply.sys, "platform", "win32")
    monkeypatch.setattr(update_apply.subprocess, "Popen", lambda cmd, **kw: calls.append((cmd, kw)))
    assert update_apply.apply("installer", tmp_path / "setup.exe") == {"result": "installer_started"}
    cmd, kw = calls[0]
    assert cmd == [str(tmp_path / "setup.exe"), *update_apply.INSTALLER_ARGS] and "shell" not in kw


def test_stale_staging_folders_are_cleaned(tmp_path):
    up, _ = make(tmp_path, Site(manifest()), now=lambda: 10 ** 9)
    old = up.dir / "stage-old"
    old.mkdir(parents=True)
    os.utime(old, (1, 1))
    up.cleanup()
    assert not old.exists()


def test_a_shipped_build_ignores_environment_overrides(monkeypatch):
    from vortexmc.services import updater
    env = {"VORTEX_UPDATE_REPO": "evil/repo", "VORTEX_UPDATE_KEY": "AAAA"}
    assert updater.release_identity(env) == ("evil/repo", "AAAA")
    monkeypatch.setattr(updater, "is_frozen", lambda: True)
    from vortexmc import release_info
    assert updater.release_identity(env) == (release_info.UPDATE_REPO, release_info.UPDATE_PUBLIC_KEY)
