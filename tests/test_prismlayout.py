"""Prism Layout (js/layouts/prismlayout/, docs/layouts/prism/SPEC.md): saved settings can select it and fall back from it,
its own saved key is validated and survives a reset, and its shell replaces the sidebar without losing a page."""
import json
import shutil
import subprocess

import pytest

from vortexmc.core.config import DEFAULTS, LAYOUTS, ConfigStore
from vortexmc.core.paths import ui_dir
from vortexmc.core.uiserver import UIServer

OLD = {"version": 7, "ui": {"layout": "vortex", "nav": "sidebar", "density": "comfortable", "accent": "#123456", "radius": 9}}


def load(tmp_path, data):
    path = tmp_path / "config.json"
    path.write_text(json.dumps(data))
    store = ConfigStore(path)
    store.load()
    return store


def test_saved_settings_select_prism_layout_and_keep_the_rest(tmp_path):
    assert "prismlayout" in LAYOUTS
    ui = load(tmp_path, {**OLD, "ui": {**OLD["ui"], "layout": "prismlayout"}}).get()["ui"]
    assert (ui["layout"], ui["nav"], ui["accent"], ui["radius"]) == ("prismlayout", "sidebar", "#123456", 9)


def test_settings_saved_before_prism_layout_load_with_an_empty_state(tmp_path):
    ui = load(tmp_path, OLD).get()["ui"]
    assert ui["layout"] == "vortex" and ui["prismlayout"] == {} == DEFAULTS["ui"]["prismlayout"]


def test_switching_back_keeps_groups_and_notes(tmp_path):
    store = load(tmp_path, OLD)
    state = {"groups": {"Modded": ["seed-1", "seed-2"]}, "collapsed": ["Modded"], "notes": {"seed-1": "bring torches"}, "menubar": True}
    store.update({"ui": {"layout": "prismlayout", "prismlayout": state}})
    store.update({"ui": {"layout": "vortex"}})
    ui = load(tmp_path, json.loads((tmp_path / "config.json").read_text())).get()["ui"]
    assert ui["layout"] == "vortex" and ui["prismlayout"] == state


@pytest.mark.parametrize("bad", [
    {"groups": {"a": ["../x"]}}, {"groups": {"<b>": ["seed-1"]}}, {"collapsed": "all"}, {"notes": {"seed-1": "x" * 8001}},
    {"menubar": "yes"}, {"unknown": 1}, [], {"groups": {str(i): [] for i in range(65)}},
])
def test_a_bad_prism_layout_state_is_refused_and_the_saved_one_stays(tmp_path, bad):
    store = load(tmp_path, OLD)
    store.update({"ui": {"prismlayout": {"notes": {"seed-1": "kept"}}}})
    with pytest.raises(Exception):
        store.update({"ui": {"prismlayout": bad}})
    assert store.get()["ui"]["prismlayout"]["notes"] == {"seed-1": "kept"}


def test_a_broken_saved_state_falls_back_to_empty_without_losing_other_settings(tmp_path):
    ui = load(tmp_path, {**OLD, "ui": {**OLD["ui"], "layout": "prismlayout", "prismlayout": {"groups": 5}}}).get()["ui"]
    assert ui["prismlayout"] == {} and ui["layout"] == "prismlayout" and ui["accent"] == "#123456"


@pytest.mark.skipif(shutil.which("node") is None, reason="node not installed")
def test_what_the_picker_saves_is_accepted_by_the_config_store(tmp_path):
    script = f"const m = await import({json.dumps((ui_dir() / 'js' / 'layouts' / 'registry.js').as_uri())}); console.log(JSON.stringify(m.REGISTRY));"
    res = subprocess.run(["node", "--input-type=module", "-e", script], capture_output=True, text=True)
    assert res.returncode == 0, res.stderr
    entry = next(e for e in json.loads(res.stdout) if e["id"] == "prismlayout")
    assert entry["name"] == "Prism Layout"
    store = load(tmp_path, OLD)
    patch = {"layout": entry["id"], "nav": entry["nav"], "density": entry["density"], "preset_id": "", **entry["look"]}   # pages/settings/layout.js
    ui = store.update({"ui": patch})["ui"]
    assert {k: ui[k] for k in patch} == patch


# --- in the browser ----------------------------------------------------------------------------------------------------

playwright = pytest.importorskip("playwright.sync_api")


@pytest.fixture(scope="module")
def browser():
    with playwright.sync_playwright() as p:
        try:
            b = p.chromium.launch()
        except Exception as e:
            pytest.skip(f"chromium unavailable: {e}")
        yield b
        b.close()


@pytest.fixture(scope="module")
def base():
    server = UIServer(ui_dir())
    url = server.start()
    yield url
    server.stop()


def open_page(browser, base, route="", query="layout=prismlayout", width=1280, height=820):
    page = browser.new_context(viewport={"width": width, "height": height}).new_page()
    problems = []
    page.on("console", lambda m: problems.append(m.text) if m.type == "error" else None)
    page.on("pageerror", lambda e: problems.append(str(e)))
    page.goto(f"{base}/?mock=1&seed=1&servers=seed&skin=0&{query}{route}")
    page.wait_for_selector(".page", timeout=10000)
    page.wait_for_timeout(900)
    return page, problems


VISIBLE = "(sel) => { const e = document.querySelector(sel); return !!e && getComputedStyle(e).display !== 'none' && e.offsetWidth > 0; }"


def test_the_shell_replaces_the_sidebar_and_starts_on_the_instance_list(browser, base):
    page, problems = open_page(browser, base)
    assert page.evaluate("location.hash") == "#/instances" and page.evaluate("document.documentElement.dataset.plWindow") == "main"
    assert not page.evaluate(VISIBLE, ".sidebar") and not page.evaluate(VISIBLE, ".topbar")
    assert [page.evaluate(VISIBLE, s) for s in (".pl-toolbar", ".pl-newsbar", ".pl-statusbar")] == [True] * 3
    assert page.locator(".pl-tool").evaluate_all("(els) => els.map((e) => e.dataset.key)") == ["add", "folders", "settings", "help", "update", "vortex"]
    for moved in ("#account-menu", "#palette-button", "#preset-chip", "#notify", "#task-pill"):    # VortexMC's tools moved, none lost
        assert page.evaluate("(sel) => !!document.querySelector(sel).closest('.pl-toolbar, .pl-statusbar')", moved), moved
    assert page.evaluate("document.documentElement.scrollWidth <= innerWidth")
    page.context.close()
    assert problems == []


def test_every_vortex_page_opens_as_a_window_with_a_way_back(browser, base):
    page, problems = open_page(browser, base)
    for route in ("#/", "#/discover", "#/horizon", "#/accounts", "#/settings", "#/trash", "#/security", "#/themelab", "#/instance?id=seed-1"):
        page.evaluate("(h) => { location.hash = h; }", route)
        page.wait_for_timeout(700)
        assert page.evaluate(VISIBLE, ".pl-hostbar") and page.locator(".pl-host-title").inner_text().strip(), route
        assert page.evaluate("(() => { const v = document.getElementById('view'); return v.scrollWidth <= v.clientWidth; })()"), route
    page.locator('[data-key="close-window"]').click()
    page.wait_for_timeout(400)
    assert page.evaluate("location.hash") == "#/instances" and not page.evaluate(VISIBLE, ".pl-hostbar")
    page.context.close()
    assert problems == []


def test_the_vortex_menu_reaches_vortex_only_pages_and_ctrl_n_adds_an_instance(browser, base):
    page, problems = open_page(browser, base)
    page.locator('.pl-tool[data-key="vortex"]').click()
    assert page.locator(".menu-item[data-key]").evaluate_all("(els) => els.map((e) => e.dataset.key)") == ["home", "discover", "horizon", "trash", "security", "themelab", "design"]
    page.locator('.menu-item[data-key="home"]').click()
    page.wait_for_timeout(700)
    assert page.evaluate("location.hash") == "#/" and page.locator(".page .btn-play").count() >= 1
    page.keyboard.press("Control+w")
    page.wait_for_timeout(400)
    assert page.evaluate("location.hash") == "#/instances"
    page.keyboard.press("Control+n")
    page.wait_for_selector("dialog[open]", timeout=5000)
    page.context.close()
    assert problems == []


def test_picking_prism_layout_in_settings_reloads_the_app(browser, base):
    """The mock backend forgets its config on reload, so this checks the pick leads to a reload; what gets saved is
    checked against the real config store in test_what_the_picker_saves_is_accepted_by_the_config_store."""
    page, problems = open_page(browser, base, "#/settings?section=layout", query="")
    page.evaluate("window.__before = true")
    with page.expect_navigation(timeout=10000):
        page.locator('label.choice:has(input[value="prismlayout"])').click()
    assert page.evaluate("window.__before") is None
    page.context.close()


def test_other_themes_lite_and_reduced_motion_keep_the_shell_whole(browser, base):
    for query in ("theme=light", "theme=amoled", "theme=glass-dark", "theme=high-contrast", "lite=1", "motion=reduced", "nav=sidebar"):
        for width in (900, 1100, 1400):
            page, problems = open_page(browser, base, query=f"layout=prismlayout&{query}", width=width)
            assert page.evaluate(VISIBLE, ".pl-toolbar") and page.evaluate("document.documentElement.scrollWidth <= innerWidth"), (query, width)
            assert page.evaluate("(() => { const b = document.querySelector('.pl-toolbar').getBoundingClientRect(); return b.height; })()") == 38, (query, width)
            page.context.close()
            assert problems == [], (query, width)
