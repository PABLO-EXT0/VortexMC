import json
import sys

from vortexmc.core import paths as paths_mod
from vortexmc.core.config import DEFAULTS, ConfigStore
from vortexmc.core.errors import ValidationError
import pytest


def test_env_override(monkeypatch, tmp_path):
    monkeypatch.setenv("VORTEXMC_HOME", str(tmp_path / "x"))
    assert paths_mod.default_data_dir() == (tmp_path / "x").resolve()


@pytest.mark.parametrize("plat,needle", [("win32", "VortexMC"), ("darwin", "Application Support"), ("linux", "vortexmc")])
def test_platform_dirs(monkeypatch, plat, needle):
    monkeypatch.setattr(sys, "platform", plat)
    monkeypatch.setenv("APPDATA", "/tmp/appdata")
    monkeypatch.setenv("XDG_DATA_HOME", "/tmp/xdg")
    assert needle in str(paths_mod.default_data_dir())


def test_ensure_and_folder_allowlist(tmp_path):
    p = paths_mod.Paths(tmp_path / "h")
    p.ensure()
    assert all(d.is_dir() for d in p.all_dirs())
    assert p.folder("logs") == p.logs_dir
    assert p.folder("../etc") is None


def test_ui_dir_has_index():
    assert (paths_mod.ui_dir() / "index.html").is_file()


def test_defaults_when_missing(tmp_path):
    c = ConfigStore(tmp_path / "config.json")
    c.load()
    assert c.get()["ui"] == DEFAULTS["ui"]
    assert not (tmp_path / "config.json").exists()


def test_update_persists_and_reloads(tmp_path):
    path = tmp_path / "config.json"
    c = ConfigStore(path)
    c.load()
    out = c.update({"ui": {"theme": "amoled", "accent": "#AABBCC"}})
    assert out["ui"]["theme"] == "amoled" and out["ui"]["accent"] == "#aabbcc"
    assert json.loads(path.read_text())["version"] == 6
    c2 = ConfigStore(path)
    c2.load()
    assert c2.get()["ui"]["theme"] == "amoled"
    assert not list(tmp_path.glob("*.tmp"))


@pytest.mark.parametrize("patch", [
    {"nope": 1}, {"ui": {"nope": 1}}, {"ui": {"theme": "pink"}}, {"ui": {"accent": "red"}},
    {"ui": {"reduced_motion": "yes"}}, {"downloads": {"max_parallel": True}},
    {"downloads": {"max_parallel": 0}}, {"ui": "dark"}, "x",
])
def test_invalid_patch_rejected_and_state_unchanged(tmp_path, patch):
    c = ConfigStore(tmp_path / "config.json")
    c.load()
    before = c.get()
    with pytest.raises(ValidationError):
        c.update(patch)
    assert c.get() == before


def test_corrupt_file_is_quarantined(tmp_path):
    path = tmp_path / "config.json"
    path.write_text("{not json", encoding="utf-8")
    c = ConfigStore(path)
    c.load()
    assert c.get()["ui"] == DEFAULTS["ui"]
    assert c.warnings and list(tmp_path.glob("config.json.bad-*"))


def test_invalid_values_fall_back_individually(tmp_path):
    path = tmp_path / "config.json"
    path.write_text(json.dumps({"ui": {"theme": "light", "accent": "bad"}, "extra": 1}), encoding="utf-8")
    c = ConfigStore(path)
    c.load()
    got = c.get()
    assert got["ui"]["theme"] == "light" and got["ui"]["accent"] == DEFAULTS["ui"]["accent"]
    assert "extra" not in got and len(c.warnings) == 1
