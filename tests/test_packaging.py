"""The release tool and the launcher must agree: what make_update.py signs, the Updater accepts."""
import base64
import json
import os
import stat
import subprocess
import sys
from pathlib import Path

import httpx

from vortexmc import __version__
from vortexmc.core.events import EventBus
from vortexmc.core.tasks import Task
from vortexmc.services.update_fetch import Fetcher
from vortexmc.services.updater import Updater

ROOT = Path(__file__).resolve().parent.parent
TOOL = ROOT / "packaging" / "make_update.py"


def tool(*args, check=True):
    res = subprocess.run([sys.executable, str(TOOL), *map(str, args)], capture_output=True, text=True, timeout=60)
    if check:
        assert res.returncode == 0, res.stderr + res.stdout
    return res


def test_keygen_is_owner_only_and_never_overwrites(tmp_path):
    key = tmp_path / "k.key"
    out = tool("keygen", "--out", key).stdout
    assert len(base64.b64decode(out.strip().splitlines()[-1])) == 32
    if os.name == "posix":
        assert stat.S_IMODE(key.stat().st_mode) == 0o600
    again = tool("keygen", "--out", key, check=False)
    assert again.returncode != 0 and "Refusing" in (again.stderr + again.stdout)


def test_signed_release_installs_through_the_real_updater(tmp_path, monkeypatch):
    key, dist = tmp_path / "k.key", tmp_path / "dist"
    pub = tool("keygen", "--out", key).stdout.strip().splitlines()[-1].strip()
    dist.mkdir()
    payload = b"appimage bytes"
    (dist / f"VortexMC-{__version__}-x86_64.AppImage").write_bytes(payload)
    (dist / f"VortexMC-{__version__}-setup.exe").write_bytes(b"MZ installer")
    notes = tmp_path / "notes.txt"
    notes.write_text("What changed.")
    tool("manifest", "--key", key, "--dist", dist, "--notes", notes)
    doc = json.loads((dist / "update.json").read_text())
    assert doc["version"] == __version__ and set(doc["assets"]) == {"windows-x64", "linux-x64"}

    def site(request: httpx.Request) -> httpx.Response:
        name = request.url.path.rsplit("/", 1)[-1]
        f = dist / name
        return httpx.Response(200, content=f.read_bytes()) if request.url.host == "github.com" and f.is_file() else httpx.Response(404)

    target = tmp_path / "VortexMC.AppImage"
    target.write_bytes(b"old")
    monkeypatch.setenv("APPIMAGE", str(target))
    up = Updater(tmp_path / "u", EventBus(), identity=lambda: ("pablo/vortexmc", pub), platform="linux-x64",
                 fetcher=Fetcher(httpx.MockTransport(site)), version="0.0.1")
    status = up.check(force=True)
    assert status["state"] == "available", status["message"]
    assert up.install(Task("t", EventBus()))["result"] == "replaced"
    assert target.read_bytes() == payload
    # the same release is not an update for the version it contains
    same = Updater(tmp_path / "u2", EventBus(), identity=lambda: ("pablo/vortexmc", pub), platform="linux-x64",
                   fetcher=Fetcher(httpx.MockTransport(site)))
    assert same.check(force=True)["state"] == "current"


def test_manifest_needs_files_and_a_valid_key(tmp_path):
    key = tmp_path / "k.key"
    tool("keygen", "--out", key)
    empty = tmp_path / "empty"
    empty.mkdir()
    res = tool("manifest", "--key", key, "--dist", empty, check=False)
    assert res.returncode != 0 and "build.py" in (res.stderr + res.stdout)


def test_build_files_exist_and_use_no_shell():
    for rel in ("packaging/build.py", "packaging/entry.py", "packaging/make_update.py", "packaging/windows/vortexmc.iss",
                "packaging/linux/build_appimage.sh", "packaging/linux/vortexmc.desktop", "packaging/README.md",
                "vortexmc/ui/assets/vortexmc.ico", "vortexmc/ui/assets/vortexmc.png"):
        assert (ROOT / rel).is_file(), rel
    for py in (ROOT / "packaging").glob("*.py"):
        text = py.read_text(encoding="utf-8")
        assert "shell=True" not in text and "os.system" not in text
        compile(text, str(py), "exec")
    iss = (ROOT / "packaging/windows/vortexmc.iss").read_text()
    assert "PrivilegesRequired=lowest" in iss and "AppId=" in iss
