import threading
import time

from vortexmc.core.errors import NotFoundError, VortexError
from vortexmc.core.events import EventBus
from vortexmc.core.tasks import TaskManager
import pytest


def wait_for(pred, timeout=3.0):
    end = time.time() + timeout
    while time.time() < end:
        if pred():
            return True
        time.sleep(0.01)
    return False


def test_bus_filters_unsubscribes_and_isolates_failures():
    bus = EventBus()
    seen, all_seen = [], []
    off = bus.subscribe(lambda n, d: seen.append(d), "a")
    bus.subscribe(lambda n, d: all_seen.append(n))
    bus.subscribe(lambda n, d: 1 / 0)
    bus.emit("a", 1)
    bus.emit("b", 2)
    off()
    bus.emit("a", 3)
    assert seen == [1] and all_seen == ["a", "b", "a"]


def test_task_success_emits_running_then_done():
    bus, events = EventBus(), []
    bus.subscribe(lambda n, d: events.append(d["state"]), "task")
    tm = TaskManager(bus)
    t = tm.start("ok", lambda task: task.update(0.5, "half"))
    assert wait_for(lambda: t.finished)
    assert events[0] == "running" and events[-1] == "done" and t.progress == 1.0


def test_task_errors_are_captured():
    tm = TaskManager(EventBus())
    t1 = tm.start("a", lambda task: (_ for _ in ()).throw(VortexError("nice message")))
    t2 = tm.start("b", lambda task: 1 / 0)
    assert wait_for(lambda: t1.finished and t2.finished)
    assert (t1.state, t1.error) == ("error", "nice message")
    assert t2.state == "error" and "Unexpected" in t2.error


def test_cancel():
    tm = TaskManager(EventBus())
    started = threading.Event()

    def work(task):
        started.set()
        while True:
            task.check_cancelled()
            time.sleep(0.01)

    t = tm.start("loop", work)
    assert started.wait(2)
    assert tm.cancel(t.id) is True
    assert wait_for(lambda: t.finished) and t.state == "cancelled"
    assert tm.cancel(t.id) is False
    with pytest.raises(NotFoundError):
        tm.cancel("missing")


def test_progress_events_are_throttled():
    bus, count = EventBus(), []
    bus.subscribe(lambda n, d: count.append(1), "task")
    tm = TaskManager(bus)

    def spam(task):
        for i in range(2000):
            task.update(i / 2000)

    t = tm.start("spam", spam)
    assert wait_for(lambda: t.finished)
    assert len(count) < 50
