"""Every Open folder button (instances of any kind, Horizon mods, worlds, screenshots, backups, Settings data folders) in the Linux release.

The release is a PyInstaller build: its bootloader puts the bundle's own lib folder first on LD_LIBRARY_PATH (keeping the
player's value in LD_LIBRARY_PATH_ORIG). xdg-open and the file manager it starts inherited that, loaded the bundle's
build-distro libssl/libcrypto/libreadline instead of the system's, and quit. open_path never looked at the exit code, so the
click did nothing and no error showed. The fake xdg-open below fails the same way while the bundle is on its library path."""
import os
import stat
import sys
import textwrap

import pytest
from nativefx_api import add_mod, hz, make  # noqa: F401  (hz is a fixture)

from vortexmc.core import osutil

pytestmark = pytest.mark.skipif(sys.platform == "win32", reason="xdg-open path (Linux); Windows uses os.startfile")


@pytest.fixture
def frozen_linux(tmp_path, monkeypatch):
    """The environment the release runs in, plus an xdg-open that records what it was asked to open."""
    bundle = tmp_path / "AppDir" / "usr" / "bin" / "_internal"
    bundle.mkdir(parents=True)
    bin_dir = tmp_path / "fakebin"
    bin_dir.mkdir()
    opened = tmp_path / "opened.txt"
    script = bin_dir / "xdg-open"
    script.write_text(textwrap.dedent(f"""\
        #!/bin/sh
        case ":$LD_LIBRARY_PATH:" in
          *":{bundle}:"*) echo "symbol lookup error: bundled libreadline.so.8" >&2; exit 127 ;;
        esac
        printf '%s\\n' "$1" >> "{opened}"
        exit 0
        """), encoding="utf-8")
    script.chmod(script.stat().st_mode | stat.S_IXUSR)
    monkeypatch.setattr(sys, "platform", "linux")
    monkeypatch.setattr(sys, "frozen", True, raising=False)
    monkeypatch.setattr(sys, "_MEIPASS", str(bundle), raising=False)
    monkeypatch.setenv("PATH", f"{bin_dir}{os.pathsep}{os.environ.get('PATH', '')}")
    monkeypatch.setenv("LD_LIBRARY_PATH", str(bundle))
    monkeypatch.setenv("LD_LIBRARY_PATH_ORIG", "/opt/player/lib")
    return opened


def lines(path):
    return path.read_text(encoding="utf-8").splitlines() if path.is_file() else []


def test_instance_folder_opens_for_a_horizon_instance(hz, frozen_linux):
    iid = make(hz)
    res = hz.api.open_instance_folder(iid)
    assert res["ok"], res
    assert lines(frozen_linux) == [res["data"]]


def test_mod_row_folder_button_opens_the_mods_folder(hz, frozen_linux):
    iid = make(hz)
    add_mod(hz, iid)
    mod = hz.api.horizon_native_view(iid)["data"]["mods"][0]
    res = hz.api.horizon_reveal_mod(iid, mod["file"])
    assert res["ok"], res
    folder = hz.game.instances.game_dir(iid) / mod["file"].split("/")[0]
    assert lines(frozen_linux) == [str(folder)]


def test_horizon_mods_folder_opens(hz, frozen_linux):
    iid = make(hz)
    res = hz.api.open_horizon_mods(iid)
    assert res["ok"], res
    assert lines(frozen_linux) == [res["data"]]


def test_file_manager_gets_the_players_library_path_back(monkeypatch):
    monkeypatch.setattr(sys, "frozen", True, raising=False)
    env = osutil.desktop_env({"LD_LIBRARY_PATH": "/bundle", "LD_LIBRARY_PATH_ORIG": "/opt/lib", "HOME": "/h", "VORTEX_CF_API_KEY": "k"})
    assert env["LD_LIBRARY_PATH"] == "/opt/lib" and "LD_LIBRARY_PATH_ORIG" not in env and env["HOME"] == "/h"
    assert "VORTEX_CF_API_KEY" not in env
    assert "LD_LIBRARY_PATH" not in osutil.desktop_env({"LD_LIBRARY_PATH": "/bundle"})


def test_running_from_source_keeps_the_library_path(monkeypatch):
    monkeypatch.delattr(sys, "frozen", raising=False)
    assert osutil.desktop_env({"LD_LIBRARY_PATH": "/mine"})["LD_LIBRARY_PATH"] == "/mine"


def test_an_opener_that_fails_is_an_error_with_the_path(hz, tmp_path, monkeypatch):
    """Nothing may fail silently: the toast names the folder so the player can go there by hand."""
    bin_dir = tmp_path / "failbin"
    bin_dir.mkdir()
    for name in ("xdg-open", "gio"):
        (bin_dir / name).write_text("#!/bin/sh\nexit 4\n", encoding="utf-8")
        (bin_dir / name).chmod(0o755)
    monkeypatch.setattr(sys, "platform", "linux")
    monkeypatch.setenv("PATH", str(bin_dir))
    iid = make(hz)
    res = hz.api.open_instance_folder(iid)
    assert not res["ok"]
    assert str(hz.game.instances.game_dir(iid)) in res["error"]["message"]


def test_no_opener_installed_is_an_error(tmp_path, monkeypatch):
    monkeypatch.setattr(sys, "platform", "linux")
    monkeypatch.setenv("PATH", str(tmp_path / "empty"))
    with pytest.raises(osutil.VortexError) as e:
        osutil.open_path(tmp_path)
    assert str(tmp_path) in e.value.message


# --- every other Open folder button: Java instances, worlds, screenshots, backups, and the data folders in Settings ---
@pytest.mark.parametrize("spec", [{}, {"loader": "fabric", "loader_version": "0.16.9"}])
def test_instance_folder_opens_for_a_java_instance(hz, frozen_linux, spec):
    iid = hz.game.instances.create("J", "1.21.1", **spec)["id"]
    res = hz.api.open_instance_folder(iid)
    assert res["ok"], res
    assert lines(frozen_linux) == [res["data"]]


@pytest.mark.parametrize("kind", ["vanilla", "horizon"])
def test_screenshots_and_backups_folders_open(hz, frozen_linux, kind):
    iid = hz.game.instances.create("I", "26.3" if kind == "horizon" else "1.21.1", kind=kind)["id"]
    shots = hz.api.open_screenshots_folder(iid)
    backups = hz.api.open_backups_folder(iid)
    assert shots["ok"] and backups["ok"], (shots, backups)
    assert lines(frozen_linux) == [shots["data"], backups["data"]]


def test_world_folder_opens(hz, frozen_linux):
    iid = hz.game.instances.create("W", "1.21.1")["id"]
    world = hz.game.instances.game_dir(iid) / "saves" / "My World"
    world.mkdir(parents=True)
    (world / "level.dat").write_bytes(b"")
    res = hz.api.open_world_folder(iid, "My World")
    assert res["ok"], res
    assert lines(frozen_linux) == [str(world)]


@pytest.mark.parametrize("which", ["data", "logs", "instances", "backups", "cache", "themes", "exports", "updates", "trash"])
def test_settings_data_folders_open(hz, frozen_linux, which):
    res = hz.api.open_folder(which)
    assert res["ok"], res
    assert lines(frozen_linux) == [res["data"]]
