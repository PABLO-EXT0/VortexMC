"""Minimize-on-launch, close-to-tray and the tray menu, with a fake window and tray (the Win32 icon needs Windows)."""
import time

from vortexmc.core.events import EventBus
from vortexmc.services import tray_win
from vortexmc.services.app_services import NullTray
from vortexmc.services.window_ctl import WindowController


class Closing(list):
    def __iadd__(self, fn):
        self.append(fn)
        return self


class FakeWindow:
    def __init__(self):
        self.calls, self.events = [], type("E", (), {"closing": Closing()})()

    def __getattr__(self, name):
        if name in ("minimize", "restore", "hide", "show", "destroy"):
            return lambda: self.calls.append(name)
        raise AttributeError(name)


class FakeTray:
    def __init__(self, active):
        self.active = active


def setup(minimize=True, tray=False, close_to_tray=False, tray_active=False, last=None, played=None):
    cfg = {"minimize_on_launch": minimize, "tray": tray, "close_to_tray": close_to_tray}
    bus, win = EventBus(), FakeWindow()
    ctl = WindowController(bus, lambda: cfg, FakeTray(tray_active), lambda: last, (played.append if played is not None else print))
    ctl.attach(win)
    return ctl, bus, win, cfg


def test_minimizes_when_the_game_runs_and_returns_when_it_ends():
    ctl, bus, win, _ = setup()
    bus.emit("game", {"instance_id": "a", "state": "preparing"})
    assert win.calls == []                                   # still preparing: the player is watching the progress
    bus.emit("game", {"instance_id": "a", "state": "running"})
    assert win.calls == ["minimize"]
    bus.emit("game", {"instance_id": "a", "state": "stopped"})
    assert win.calls == ["minimize", "show", "restore"]


def test_two_games_wait_for_the_last_one_and_a_crash_returns_at_once():
    ctl, bus, win, _ = setup()
    bus.emit("game", {"instance_id": "a", "state": "running"})
    bus.emit("game", {"instance_id": "b", "state": "running"})
    bus.emit("game", {"instance_id": "a", "state": "stopped"})
    assert win.calls == ["minimize"]
    bus.emit("game", {"instance_id": "b", "state": "crashed"})
    assert win.calls[-2:] == ["show", "restore"]


def test_setting_off_and_manual_return_are_respected():
    ctl, bus, win, cfg = setup(minimize=False)
    bus.emit("game", {"instance_id": "a", "state": "running"})
    bus.emit("game", {"instance_id": "a", "state": "stopped"})
    assert win.calls == []                                   # never touched, nothing to give back


def test_hides_to_the_tray_only_when_the_tray_is_really_there():
    _, bus, win, _ = setup(tray=True, tray_active=True)
    bus.emit("game", {"instance_id": "a", "state": "running"})
    assert win.calls == ["hide"]
    _, bus, win, _ = setup(tray=True, tray_active=False)     # the tray failed to start: fall back to the taskbar
    bus.emit("game", {"instance_id": "a", "state": "running"})
    assert win.calls == ["minimize"]


def test_close_to_tray_cancels_the_close_unless_quitting():
    ctl, _, win, cfg = setup(tray=True, close_to_tray=True, tray_active=True)
    closing = win.events.closing[0]
    assert closing() is False and win.calls == ["hide"]
    ctl.quit()
    assert win.calls[-1] == "destroy" and closing() is True
    ctl, _, win, _ = setup(tray=True, close_to_tray=True, tray_active=False)
    assert win.events.closing[0]() is True                   # no tray icon: closing really closes, or the app would be unreachable
    ctl, _, win, _ = setup(tray=True, close_to_tray=False, tray_active=True)
    assert win.events.closing[0]() is True


def test_tray_menu_and_actions():
    played = []
    ctl, _, win, _ = setup(last={"id": "abc", "name": "Fish & Chips " + "x" * 80}, played=played)
    items = ctl.tray_items()
    assert [k for k, _ in items] == ["open", "play:abc", "-", "quit"]
    assert items[1][1].startswith("Play Fish && Chips") and len(items[1][1]) <= 50
    assert [k for k, _ in setup(last=None)[0].tray_items()] == ["open", "-", "quit"]
    ctl.tray_select("open")
    assert win.calls == ["show", "restore"]
    ctl.tray_select("play:abc")
    for _ in range(50):
        if played:
            break
        time.sleep(0.02)
    assert played == ["abc"]
    ctl.tray_select("play:../x")           # ids are only ever passed on to the launcher, which validates them
    ctl.tray_select("quit")
    assert win.calls[-1] == "destroy"


def test_a_failed_tray_launch_brings_the_window_back():
    def boom(_id):
        raise RuntimeError("no account")
    ctl, _, win, _ = setup(last={"id": "a", "name": "A"})
    ctl._play = boom
    ctl.tray_select("play:a")
    for _ in range(50):
        if "show" in win.calls:
            break
        time.sleep(0.02)
    assert "show" in win.calls


def test_tray_is_windows_only_and_fails_safe(tmp_path):
    assert tray_win.supported() == (tray_win.sys.platform == "win32")
    if not tray_win.supported():
        t = tray_win.WinTray(tmp_path / "x.ico")
        assert t.start(lambda: [], lambda: None, lambda k: None) is False and t.active is False
        t.stop()
    assert NullTray().start() is False and NullTray().active is False
    assert tray_win.menu_label("a&b\x00c") == "a&&bc"
