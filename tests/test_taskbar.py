"""Taskbar progress: what the tasks add up to, and each OS backend's calls (the real OS calls are not run here)."""
import sys
import time

from vortexmc.core.events import EventBus
from vortexmc.services import taskbar_linux, taskbar_mac, taskbar_win
from vortexmc.services.taskbar import Taskbar


class Fake:
    name = "fake"
    active = True

    def __init__(self):
        self.calls = []

    def start(self, window):
        self.calls.append(("start", window))

    def set(self, state, fraction):
        self.calls.append((state, round(fraction, 2)))

    def stop(self):
        self.calls.append(("stop",))


def task(i, state="running", progress=None, step="", finished=None):
    return {"id": i, "state": state, "progress": progress, "step": step, "finished": finished}


def feed(tb, bus, *tasks):
    for t in tasks:
        bus.emit("task", t)


def test_mean_of_running_tasks_then_clears_when_done():
    bus, fake, titles = EventBus(), Fake(), []
    tb = Taskbar(bus, fake, titles.append)
    feed(tb, bus, task("a", progress=0.2), task("b", progress=0.6))
    assert fake.calls[-1] == ("normal", 0.4) and titles[-1] == "40% · VortexMC"
    feed(tb, bus, task("a", "done", 1.0, finished=1), task("b", "done", 1.0, finished=1))
    assert fake.calls[-1] == ("none", 0.0) and titles[-1] == "VortexMC"


def test_running_without_numbers_is_indeterminate():
    bus, fake = EventBus(), Fake()
    tb = Taskbar(bus, fake)
    feed(tb, bus, task("a"))
    assert fake.calls[-1] == ("indeterminate", 0.0)


def test_launch_tasks_are_not_downloads():
    bus, fake = EventBus(), Fake()
    tb = Taskbar(bus, fake)
    feed(tb, bus, task("launch", progress=0.5, step="java"))
    assert fake.calls == [] and tb.status()["state"] == "none"


def test_a_failure_flashes_red_then_clears(monkeypatch):
    import vortexmc.services.taskbar as mod
    monkeypatch.setattr(mod, "ERROR_FLASH", 0.1)
    bus, fake = EventBus(), Fake()
    tb = Taskbar(bus, fake)
    feed(tb, bus, task("a", progress=0.5), task("a", "error", 0.5, finished=1))
    assert fake.calls[-1] == ("error", 1.0)
    time.sleep(0.3)
    assert fake.calls[-1] == ("none", 0.0)


def test_a_broken_backend_never_breaks_the_task_events():
    class Broken(Fake):
        def set(self, *a):
            raise RuntimeError("boom")
    bus = EventBus()
    tb = Taskbar(bus, Broken(), lambda t: 1 / 0)
    feed(tb, bus, task("a", progress=0.5))
    assert tb.status()["state"] == "normal"


def test_linux_sends_the_launcher_entry_signal_as_an_argument_list(monkeypatch):
    sent = []
    monkeypatch.setattr(sys, "platform", "linux")
    monkeypatch.setattr(taskbar_linux.shutil, "which", lambda n: "/usr/bin/gdbus")
    backend = taskbar_linux.LinuxTaskbar(run=lambda argv, **kw: sent.append((argv, kw)))
    assert backend.start() is True
    backend.set("normal", 0.5)
    argv, kw = sent[0]
    assert isinstance(argv, list) and "shell" not in kw
    assert argv[:3] == ["/usr/bin/gdbus", "emit", "--session"] and "com.canonical.Unity.LauncherEntry.Update" in argv
    assert "application://vortexmc.desktop" in argv and "'progress': <0.5>" in argv[-1] and "<true>" in argv[-1]
    backend.set("normal", 0.5)                                 # same value: nothing new is sent
    assert len(sent) == 1
    backend.set("none", 0)
    assert "<false>" in sent[-1][0][-1]


def test_linux_without_gdbus_is_inactive_and_silent(monkeypatch):
    monkeypatch.setattr(taskbar_linux.shutil, "which", lambda n: None)
    backend = taskbar_linux.LinuxTaskbar(run=lambda *a, **k: (_ for _ in ()).throw(AssertionError("must not run")))
    assert backend.start() is False
    backend.set("normal", 0.3)
    assert backend.active is False


def test_other_platform_backends_decline_politely_here():
    assert taskbar_win.supported() is False and taskbar_win.WinTaskbar().start(object()) is False
    assert taskbar_mac.MacTaskbar().start() is False
    win = taskbar_win.WinTaskbar()
    win.set("normal", 7)                                       # clamps, never raises, does nothing without a window
    assert win._wish == ("normal", 1.0)


def test_status_names_the_backend():
    tb = Taskbar(EventBus(), Fake())
    assert tb.status() == {"backend": "fake", "active": True, "state": "none", "fraction": 0.0}
