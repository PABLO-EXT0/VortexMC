"""Old saved settings (every format back to version 1) load through the real config loader and paint in the real UI:
no page error, a visible app, a valid theme, the saved accent and colors on the tokens, per-page accent on and off."""
import json
import threading
from functools import partial
from http.server import SimpleHTTPRequestHandler, ThreadingHTTPServer

import pytest

from vortexmc.core.config import ConfigStore
from vortexmc.core.paths import ui_dir

sync = pytest.importorskip("playwright.sync_api")

OLD = {
    # version 1: no theme ids, stored colors, a theme that no longer exists, a layout that is gone
    "v1-colors": {"version": 1, "ui": {"theme": "dark", "accent": "#7c8cff", "colors": {"bg": "#101010", "danger": "#ff0000"}, "radius": 6}},
    "v1-removed-theme": {"version": 1, "ui": {"theme": "tide", "accent": "#ff7eb6", "layout": "crit", "density": "compact"}},
    "v1-empty": {"version": 1},
    "v3-glass": {"version": 3, "ui": {"theme": "glass-dark", "accent": "#4fd0d8", "glass_intensity": 30, "hero_particles": False, "font": "mono"}},
    "v6-saved-theme": {"version": 6, "ui": {"theme": "light", "theme_id": "mine", "accent": "#c58bff", "themes": [
        {"id": "mine", "name": "Mine", "values": {"theme": "light", "accent": "#c58bff", "colors": {"bg": "#ffffff"}}}]}},
    "v7-page-accents": {"version": 7, "ui": {"theme": "dark", "accent": "#f7a830", "page_accents": {"instances": "#52db9c"}}},
    "junk": {"version": 7, "ui": {"theme": 5, "accent": "red", "colors": "no", "radius": 999, "page_accents": [1]}},
}


class Quiet(SimpleHTTPRequestHandler):
    def log_message(self, *args):
        pass


@pytest.fixture(scope="module")
def base():
    server = ThreadingHTTPServer(("127.0.0.1", 0), partial(Quiet, directory=str(ui_dir())))
    threading.Thread(target=server.serve_forever, daemon=True).start()
    yield f"http://127.0.0.1:{server.server_address[1]}"
    server.shutdown()


@pytest.fixture(scope="module")
def browser():
    with sync.sync_playwright() as p:
        try:
            b = p.chromium.launch()
        except sync.Error:
            pytest.skip("no Chromium")
        yield b
        b.close()


def load(tmp_path, raw):
    path = tmp_path / "config.json"
    path.write_text(json.dumps(raw))
    store = ConfigStore(path)
    store.load()
    return store.get()


@pytest.mark.parametrize("name", OLD)
def test_old_settings_load_and_render(tmp_path, browser, base, name):
    config = load(tmp_path, OLD[name])
    ui = config["ui"]
    assert ui["page_accents"] == ({"instances": "#52db9c"} if name == "v7-page-accents" else {}) or name == "junk"
    tab = browser.new_page(viewport={"width": 1280, "height": 860})
    errors = []
    tab.on("pageerror", lambda e: errors.append(str(e)))
    tab.goto(f"{base}/index.html?mock=1&seed=1&skin=0#/")
    tab.wait_for_selector(".preset-chip")
    tab.evaluate("(c) => import('/js/theme.js').then((m) => m.adopt(c))", config)
    tab.wait_for_timeout(150)
    css = lambda n: tab.evaluate(f"getComputedStyle(document.documentElement).getPropertyValue('{n}').trim()")  # noqa: E731
    assert tab.evaluate("document.documentElement.dataset.theme") in ("dark", "light", "amoled", "glass-dark", "glass-light", "high-contrast")
    assert tab.is_visible(".app") and tab.evaluate("getComputedStyle(document.body).backgroundColor") != "rgba(0, 0, 0, 0)"
    assert css("--accent").startswith("#") and css("--on-accent").startswith("#")
    if ui["theme"] == "dark" and ui["accent"] != "#f7a830":
        assert css("--accent") == ui["accent"]
    if ui["colors"].get("bg"):
        assert css("--bg") == ui["colors"]["bg"]
    if name == "v7-page-accents":
        tab.evaluate("location.hash = '#/instances'")
        tab.wait_for_function("getComputedStyle(document.documentElement).getPropertyValue('--accent').trim() === '#52db9c'")
        tab.evaluate("location.hash = '#/accounts'")
        tab.wait_for_function("getComputedStyle(document.documentElement).getPropertyValue('--accent').trim() === '#f7a830'")
    assert not errors
    tab.close()


def test_theme_lab_renders_and_sets_a_page_accent(browser, base):
    tab = browser.new_page(viewport={"width": 1280, "height": 860})
    errors = []
    tab.on("pageerror", lambda e: errors.append(str(e)))
    tab.goto(f"{base}/index.html?mock=1&seed=1&skin=0#/themelab")
    tab.wait_for_selector("table.table code")
    assert tab.locator("table.table tr").count() > 20
    tab.evaluate("import('/js/preset_engine.js').then((m) => m.setPageAccent('themelab', '#52db9c'))")
    tab.wait_for_function("getComputedStyle(document.documentElement).getPropertyValue('--accent').trim() === '#52db9c'")
    tab.evaluate("import('/js/preset_engine.js').then((m) => m.setPageAccent('themelab', ''))")
    tab.wait_for_function("getComputedStyle(document.documentElement).getPropertyValue('--accent').trim() === '#f7a830'")
    assert not errors
    tab.close()


def test_a_bad_page_accent_table_falls_back_to_none(tmp_path):
    assert load(tmp_path, {"version": 7, "ui": {"page_accents": {"bad page": "#123456"}}})["ui"]["page_accents"] == {}
    assert load(tmp_path, {"version": 7, "ui": {"page_accents": {"home": "red"}}})["ui"]["page_accents"] == {}
