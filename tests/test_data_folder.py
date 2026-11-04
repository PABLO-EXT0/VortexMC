"""Moving the data folder: pointer file, safe target rules, and the relaunch command."""
import json
import sys

import pytest

from vortexmc.api import Api
from vortexmc.core import datadir, relaunch
from vortexmc.core.errors import ValidationError
from vortexmc.core.paths import default_data_dir
from vortexmc.services.data_folder import DataFolder


def test_an_empty_folder_is_used_as_it_is(tmp_path):
    cur, pick = tmp_path / "cur", tmp_path / "games"
    cur.mkdir(), pick.mkdir()
    assert datadir.choose_target(pick, cur) == pick.resolve()


def test_a_busy_folder_gets_a_subfolder_and_a_new_one_is_created(tmp_path):
    cur, pick = tmp_path / "cur", tmp_path / "Documents"
    cur.mkdir(), pick.mkdir()
    (pick / "taxes.pdf").write_text("x")
    assert datadir.choose_target(pick, cur) == (pick / "VortexMC").resolve()
    assert datadir.choose_target(tmp_path / "fresh" / "deep", cur).is_dir()


def test_an_existing_vortex_folder_is_reused(tmp_path):
    cur, pick = tmp_path / "cur", tmp_path / "old"
    cur.mkdir(), pick.mkdir()
    (pick / "config.json").write_text("{}")
    (pick / "other.txt").write_text("x")
    assert datadir.choose_target(pick, cur) == pick.resolve()


def test_unusable_targets_are_refused_with_a_reason(tmp_path):
    cur = tmp_path / "cur"
    cur.mkdir()
    (tmp_path / "file.txt").write_text("x")
    for bad in (tmp_path / "file.txt", cur, cur / "inside", "/"):
        with pytest.raises(ValidationError):
            datadir.choose_target(bad, cur)


def test_an_unwritable_folder_is_refused(tmp_path, monkeypatch):
    def deny(self, *a, **k):
        raise PermissionError("read-only")
    monkeypatch.setattr(type(tmp_path), "write_bytes", deny)
    with pytest.raises(ValidationError, match="cannot write"):
        datadir.choose_target(tmp_path / "ro", tmp_path / "cur")


def test_only_the_settings_are_carried_over(tmp_path):
    cur, new = tmp_path / "cur", tmp_path / "new"
    cur.mkdir(), new.mkdir()
    (cur / "config.json").write_text('{"a": 1}')
    (cur / "accounts.json").write_text("secret")
    datadir.carry_config(cur, new)
    assert (new / "config.json").read_text() == '{"a": 1}' and not (new / "accounts.json").exists()
    (cur / "config.json").write_text('{"a": 2}')
    datadir.carry_config(cur, new)                            # never overwrites what is already there
    assert json.loads((new / "config.json").read_text()) == {"a": 1}


@pytest.mark.parametrize("raw", ["relative/path", "", 5, None, ["x"], "a\0b", "/" + "x" * 2000])
def test_a_bad_pointer_is_ignored(tmp_path, raw):
    (tmp_path / "location.json").write_text(json.dumps({"path": raw}))
    assert datadir.read_pointer(tmp_path) is None


def test_a_corrupt_pointer_is_ignored_and_a_good_one_is_read(tmp_path):
    (tmp_path / "location.json").write_text("{nope")
    assert datadir.read_pointer(tmp_path) is None
    target = tmp_path / "elsewhere"
    datadir.write_pointer(tmp_path, target)
    assert datadir.read_pointer(tmp_path) == target
    datadir.clear_pointer(tmp_path)
    datadir.clear_pointer(tmp_path)                           # clearing twice is fine
    assert datadir.read_pointer(tmp_path) is None


def test_the_pointer_decides_the_default_folder_and_the_env_wins(tmp_path, monkeypatch):
    monkeypatch.setenv("XDG_DATA_HOME", str(tmp_path / "xdg"))
    monkeypatch.setenv("APPDATA", str(tmp_path / "appdata"))
    monkeypatch.setenv("HOME", str(tmp_path))
    base = datadir.os_default_dir()
    base.mkdir(parents=True, exist_ok=True)
    assert default_data_dir() == base
    chosen = tmp_path / "chosen"
    datadir.write_pointer(base, chosen)
    assert default_data_dir() == chosen
    monkeypatch.setenv("VORTEXMC_HOME", str(tmp_path / "forced"))
    assert default_data_dir() == (tmp_path / "forced").resolve()


def folder(tmp_path):
    root, base = tmp_path / "root", tmp_path / "base"
    root.mkdir(), base.mkdir()
    (root / "config.json").write_text("{}")
    return DataFolder(root, base)


def test_choosing_sets_a_pending_folder_and_resetting_clears_it(tmp_path):
    df = folder(tmp_path)
    view = df.apply(tmp_path / "games")
    assert view["pending"] == str((tmp_path / "games").resolve()) and (tmp_path / "games" / "config.json").is_file()
    assert df.reset()["pending"] is None


def test_the_folder_cannot_change_when_the_home_is_forced(tmp_path, monkeypatch):
    df = folder(tmp_path)
    monkeypatch.setenv("VORTEXMC_HOME", str(df.root))
    assert df.view()["locked"] is True and df.view()["pending"] is None
    for call in (lambda: df.apply(tmp_path / "x"), df.reset):
        with pytest.raises(ValidationError):
            call()


def test_the_bridge_reports_and_refuses(ctx, monkeypatch):
    api = Api(ctx)
    monkeypatch.setenv("VORTEXMC_HOME", str(ctx.paths.root) if hasattr(ctx.paths, "root") else "x")
    view = api.get_data_folder()["data"]
    assert view["locked"] is True
    assert api.reset_data_folder()["ok"] is False


def test_relaunch_uses_an_argument_list_for_source_and_frozen_builds():
    assert relaunch.command(["x/app.py", "--home", "/h"], frozen=False, executable="/py") == ["/py", "-m", "vortexmc", "--home", "/h"]
    assert relaunch.command(["/opt/vortex", "--home", "/h"], frozen=True, executable="/opt/vortex") == ["/opt/vortex", "--home", "/h"]
    assert "start_new_session" in relaunch.spawn_flags() or sys.platform == "win32"
