"""The app shell's settings and window bridge (P4): nothing changes for an existing install unless the player asks."""
import json
import re
import sys

import pytest

from vortexmc.core.config import DEFAULTS, ConfigStore
from vortexmc.core.config_migrate import CONFIG_VERSION, migrate
from vortexmc.core.errors import ValidationError
from vortexmc.core.events import EventBus
from vortexmc.core.paths import ui_dir
from vortexmc.main import boot_query, frame_args
from vortexmc.services.app_services import NullTray
from vortexmc.services.window_ctl import WindowController

UI = ui_dir()


class FakeWindow:
    def __init__(self):
        self.calls = []
        self.events = type("E", (), {"closing": _Hook(), "maximized": _Hook(), "restored": _Hook()})()

    def __getattr__(self, name):
        if name in ("minimize", "maximize", "restore", "destroy"):
            return lambda: self.calls.append(name)
        if name == "resize":
            return lambda w, h: self.calls.append(("resize", w, h))
        raise AttributeError(name)


class _Hook(list):
    def __iadd__(self, fn):
        self.append(fn)
        return self


def controller(window):
    settings = {"tray": False, "close_to_tray": False, "minimize_on_launch": False}
    ctl = WindowController(EventBus(), lambda: settings, NullTray(), lambda: None, lambda _: None)
    ctl.attach(window)
    return ctl


def test_old_settings_upgrade_without_changing_the_window():
    raw = {"version": 3, "ui": {"theme": "light", "nav": "top"}}
    out = migrate(raw)
    assert out["version"] == CONFIG_VERSION == 7 and out["ui"] == raw["ui"]


def test_defaults_draw_the_title_bar_on_windows_only_and_keep_the_wide_rail():
    ui = DEFAULTS["ui"]
    windows = sys.platform == "win32"
    assert ui["title_bar"] is windows and ui["nav_compact"] is False and ui["palette_recent"] == []
    assert bool(frame_args(ui)) is windows
    q = boot_query(ui)
    assert ("titlebar=1" in q) is windows and "rail" not in q


def test_title_bar_opens_frameless_and_only_the_region_drags():
    assert frame_args({"title_bar": True}) == {"frameless": True, "easy_drag": False}
    q = boot_query({"title_bar": True, "nav_compact": True})
    assert "titlebar=1" in q and "rail=compact" in q


@pytest.mark.parametrize("bad", ["x", ["../../etc"], ["go:home"] * 7, [1], ["a:b;c"], ["javascript:alert(1)"]])
def test_palette_recent_refuses_anything_but_short_ids(tmp_path, bad):
    path = tmp_path / "config.json"
    path.write_text(json.dumps({"version": 4, "ui": {"palette_recent": bad}}), encoding="utf-8")
    c = ConfigStore(path)
    c.load()
    assert c.get()["ui"]["palette_recent"] == []


def test_palette_recent_keeps_good_ids(tmp_path):
    c = ConfigStore(tmp_path / "config.json")
    c.load()
    c.update({"ui": {"palette_recent": ["go:home", "open:abc-1", "preset:ember"]}})
    assert c.get()["ui"]["palette_recent"] == ["go:home", "open:abc-1", "preset:ember"]


def test_window_actions():
    w = FakeWindow()
    ctl = controller(w)
    assert ctl.frame_action("maximize") == {"maximized": True}
    assert ctl.frame_action("maximize") == {"maximized": False}
    ctl.frame_action("minimize")
    assert w.calls == ["maximize", "restore", "minimize"]
    with pytest.raises(ValidationError):
        ctl.frame_action("destroy")


def test_close_goes_through_the_window_so_close_to_tray_still_applies():
    w = FakeWindow()
    controller(w).frame_action("close")
    assert w.calls == ["destroy"]


def test_a_maximized_window_ignores_the_grips_and_events_keep_state():
    w = FakeWindow()
    ctl = controller(w)
    assert ctl.frame_resize(1000, 700) is True and w.calls == [("resize", 1000, 700)]
    w.events.maximized[0]()
    assert ctl.frame_resize(1200, 800) is False
    w.events.restored[0]()
    assert ctl.frame_resize(1200, 800) is True


def test_no_window_is_harmless():
    ctl = WindowController(EventBus(), lambda: {}, NullTray(), lambda: None, lambda _: None)
    assert ctl.frame_action("maximize") == {"maximized": False} and ctl.frame_resize(1000, 700) is False


def test_palette_limits_match_the_backend():
    js = (UI / "js" / "components" / "palette.js").read_text(encoding="utf-8")
    from vortexmc.core import config
    assert f"RECENT_MAX = {config.PALETTE_RECENT_MAX};" in js
    assert re.search(r"STORABLE = /\^\[a-z\]\{2,8\}:\[A-Za-z0-9_\.-\]\{1,64\}\$/", js)


def test_mark_is_a_plain_mask_with_no_script_or_link():
    svg = (UI / "assets" / "mark.svg").read_text(encoding="utf-8")
    assert "<script" not in svg and "href" not in svg.replace('xmlns="http://www.w3.org/2000/svg"', "") and "http" not in svg.replace("http://www.w3.org/2000/svg", "")


def test_nothing_uses_the_old_popovers_in_the_top_bar():
    for name in ("presetchip", "accountmenu", "notify", "tasks"):
        text = (UI / "js" / "components" / f"{name}.js").read_text(encoding="utf-8")
        assert "./popover.js" not in text, name
