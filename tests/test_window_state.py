"""Window size and position: saved debounced, restored only where a screen still is."""
from types import SimpleNamespace as NS

from vortexmc.core.config import NO_POSITION
from vortexmc.main import MIN_SIZE
from vortexmc.services.window_state import WindowState, placement


class Event:
    def __init__(self):
        self.fns = []

    def __iadd__(self, fn):
        self.fns.append(fn)
        return self

    def fire(self, *a):
        for fn in self.fns:
            fn(*a)


class Config:
    def __init__(self):
        self.data = {"window": {"width": 1180, "height": 760, "x": NO_POSITION, "y": NO_POSITION, "maximized": False}}

    def get(self):
        return self.data

    def update(self, patch):
        self.data["window"].update(patch["window"])


SCREEN = NS(x=0, y=0, width=1920, height=1080)
LEFT = NS(x=-1920, y=0, width=1920, height=1080)


def fake_window():
    return NS(events=NS(resized=Event(), moved=Event(), maximized=Event(), minimized=Event(), restored=Event(), closing=Event()))


def saved(**kw):
    return {"width": 1180, "height": 760, "x": NO_POSITION, "y": NO_POSITION, "maximized": False, **kw}


def test_first_start_leaves_the_position_to_the_os():
    assert placement(saved(), [SCREEN], MIN_SIZE) == {"width": 1180, "height": 760, "maximized": False}


def test_saved_position_on_a_second_screen_comes_back():
    assert placement(saved(x=-1500, y=100), [SCREEN, LEFT], MIN_SIZE)["x"] == -1500


def test_a_screen_that_is_gone_never_strands_the_window():
    out = placement(saved(x=-1500, y=100), [SCREEN], MIN_SIZE)
    assert "x" not in out and "y" not in out


def test_size_is_clamped_to_the_screen_and_the_minimum():
    out = placement(saved(width=5000, height=4000), [SCREEN], MIN_SIZE)
    assert (out["width"], out["height"]) == (1920, 1080)
    tiny = NS(x=0, y=0, width=800, height=500)
    out = placement(saved(), [tiny], MIN_SIZE)
    assert (out["width"], out["height"]) == MIN_SIZE


def test_no_screen_list_still_works():
    assert placement(saved(width=2000), [], MIN_SIZE)["width"] == 2000


def test_changes_are_saved_on_close_and_extremes_ignored():
    cfg, win = Config(), fake_window()
    WindowState(cfg, delay=60).attach(win)
    win.events.resized.fire(1400, 900)
    win.events.moved.fire(120, 80)
    assert cfg.data["window"]["width"] == 1180   # debounced
    win.events.minimized.fire()
    win.events.moved.fire(-32000, -32000)        # Windows parks a minimized window here
    win.events.restored.fire()
    win.events.closing.fire()
    w = cfg.data["window"]
    assert (w["width"], w["height"], w["x"], w["y"], w["maximized"]) == (1400, 900, 120, 80, False)


def test_maximizing_keeps_the_normal_size():
    cfg, win = Config(), fake_window()
    WindowState(cfg, delay=60).attach(win)
    win.events.resized.fire(1000, 700)
    win.events.maximized.fire()
    win.events.resized.fire(1920, 1040)
    win.events.closing.fire()
    assert cfg.data["window"]["width"] == 1000 and cfg.data["window"]["maximized"] is True
    win.events.restored.fire()
    win.events.closing.fire()
    assert cfg.data["window"]["maximized"] is False


def test_config_schema_accepts_and_repairs_window_values(tmp_path):
    from vortexmc.core.config import ConfigStore as Real
    c = Real(tmp_path / "config.json")
    out = c.update({"window": {"x": -1500, "y": 20, "maximized": True}})
    assert out["window"]["x"] == -1500 and out["window"]["maximized"] is True
