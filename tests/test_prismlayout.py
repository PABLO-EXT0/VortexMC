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
    for route in ("#/", "#/discover", "#/horizon", "#/accounts", "#/settings", "#/trash", "#/security", "#/themelab"):      # the instance route is the instance window, tested below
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


# --- main window (SPEC.md 1.1) -----------------------------------------------------------------------------------------

BAR_KEYS = ["bar-name", "bar-launch", "bar-launch-more", "bar-kill", "bar-edit", "bar-group", "bar-folder", "bar-export", "bar-export-more",
            "bar-copy", "bar-delete", "bar-shortcut"]
MENU_KEYS = ["rename", "change-icon", "launch-menu", "kill", "edit", "change-group", "folder", "export-menu", "copy", "delete", "shortcut"]


def saved(page):
    page.wait_for_timeout(400)     # theme.js saves 200 ms after the last change
    return page.evaluate("import('./js/api.js').then((m) => m.api.get_config()).then((c) => c.ui.prismlayout)")


def test_main_window_shows_tiles_in_a_group_and_the_instance_toolbar_in_prisms_order(browser, base):
    page, problems = open_page(browser, base)
    assert page.locator(".pl-group-name").all_inner_texts() == ["Ungrouped"]
    assert sorted(page.locator(".pl-tile-name").all_inner_texts()) == ["Fabric Daily", "Old School", "Plain Survival"]
    assert page.locator('.pl-tile[aria-selected="true"]').count() == 1
    assert page.locator(".pl-instbar [data-key]").evaluate_all("(els) => els.map((e) => e.dataset.key)") == BAR_KEYS
    assert page.locator('.pl-instbar [data-key="bar-copy"]').is_disabled() and page.locator('.pl-instbar [data-key="bar-kill"]').is_disabled()
    assert page.locator('.pl-instbar [data-key="bar-copy"]').get_attribute("title") == "Not available in VortexMC"
    assert "Total playtime:" in page.locator(".pl-status-right").inner_text() and "Minecraft" in page.locator(".pl-status-left").inner_text()
    box = page.evaluate("(() => { const t = document.querySelector('.pl-tile').getBoundingClientRect(), b = document.querySelector('.pl-instbar').getBoundingClientRect(); return [t.width, b.width]; })()")
    assert box == [100, 130]      # tile 100 px; toolbar 129 px + its 1 px border (SPEC.md 2.1)
    page.context.close()
    assert problems == []


def test_selection_follows_clicks_arrows_and_typing_and_the_context_menu_is_prisms(browser, base):
    page, problems = open_page(browser, base)
    names = page.locator(".pl-tile-name").all_inner_texts()
    page.locator(".pl-tile").nth(1).click()
    assert page.locator(".pl-instbar-name").inner_text() == names[1]
    page.keyboard.press("ArrowRight")
    assert page.locator(".pl-instbar-name").inner_text() == names[2]
    page.keyboard.press("Home")
    assert page.locator(".pl-instbar-name").inner_text() == names[0]
    page.keyboard.type("pla")
    assert page.locator(".pl-instbar-name").inner_text() == "Plain Survival"
    page.locator(".pl-tile").nth(0).click(button="right")
    assert page.locator(".menu-item[data-key]").evaluate_all("(els) => els.map((e) => e.dataset.key)") == MENU_KEYS
    assert page.locator(".menu-group").first.inner_text() == names[0]
    assert page.locator('.menu-item[data-key="copy"]').get_attribute("aria-disabled") == "true"
    page.keyboard.press("Escape")
    page.wait_for_function("!document.querySelector('.menu')")
    page.locator(".pl-view").click(position={"x": 600, "y": 400}, button="right")      # empty space
    assert page.locator(".menu-item[data-key]").evaluate_all("(els) => els.map((e) => e.dataset.key)") == ["create"]
    page.keyboard.press("Escape")
    page.wait_for_function("!document.querySelector('.menu')")
    page.locator(".pl-view").click(position={"x": 600, "y": 400})
    assert page.locator(".pl-instbar").is_hidden() and page.locator(".pl-status-left").inner_text() == "No instance selected"
    page.context.close()
    assert problems == []


def test_groups_change_collapse_rename_and_delete_and_are_saved(browser, base):
    page, problems = open_page(browser, base)
    page.locator(".pl-tile", has_text="Fabric Daily").click()
    page.keyboard.press("Control+g")
    page.locator('[data-key="group-input"]').fill("Modded")
    page.locator('[data-key="group-save"]').click()
    page.wait_for_timeout(500)
    assert page.locator(".pl-group-name").all_inner_texts() == ["Modded", "Ungrouped"]
    assert saved(page)["groups"] == {"Modded": ["seed-1"]}
    page.locator('.pl-group-head[data-group="Modded"]').click()
    assert page.locator('.pl-group[data-group="Modded"] .pl-group-body').is_hidden()
    assert saved(page)["collapsed"] == ["Modded"]
    page.locator('.pl-group-head[data-group="Modded"]').click(button="right")
    assert page.locator(".menu-item[data-key]").evaluate_all("(els) => els.map((e) => e.dataset.key)") == ["create", "delete-group", "rename-group", "group-icon"]
    page.locator('.menu-item[data-key="rename-group"]').click()
    page.locator('[data-key="name-input"]').fill("Fabric")
    page.locator('[data-key="name-save"]').click()
    page.wait_for_timeout(500)
    assert saved(page) | {"notes": {}} == {"groups": {"Fabric": ["seed-1"]}, "collapsed": ["Fabric"], "notes": {}}
    page.locator('.pl-group-head[data-group="Fabric"]').click(button="right")
    page.locator('.menu-item[data-key="delete-group"]').click()
    page.wait_for_timeout(500)
    assert page.locator(".pl-group-name").all_inner_texts() == ["Ungrouped"] and saved(page)["groups"] == {}
    page.context.close()
    assert problems == []


def test_double_click_launches_ctrl_k_kills_and_edit_opens_the_instance(browser, base):
    page, problems = open_page(browser, base)
    page.locator(".pl-tile", has_text="Plain Survival").dblclick()
    page.wait_for_function("document.querySelector('.pl-tile[data-mark=\"running\"]')", timeout=15000)
    assert page.locator('.pl-instbar [data-key="bar-launch"]').is_disabled() and not page.locator('.pl-instbar [data-key="bar-kill"]').is_disabled()
    page.keyboard.press("Control+k")
    page.wait_for_function("!document.querySelector('.pl-tile[data-mark=\"running\"]')", timeout=15000)
    assert page.locator(".palette, dialog[open]").count() == 0          # Ctrl+K is Kill here, not the palette
    page.keyboard.press("Control+Shift+P")
    page.wait_for_selector("dialog[open]", timeout=5000)
    page.keyboard.press("Escape")
    page.wait_for_timeout(400)
    page.locator(".pl-tile", has_text="Plain Survival").click()
    page.keyboard.press("Control+i")
    page.wait_for_timeout(700)
    assert page.evaluate("location.hash").startswith("#/instance?id=")
    page.context.close()
    assert problems == []


def test_main_window_holds_at_three_sizes_in_every_theme(browser, base):
    for query in ("", "theme=light", "theme=amoled", "theme=glass-dark", "theme=glass-light", "theme=high-contrast", "lite=1", "motion=reduced"):
        for width in (900, 1100, 1400):
            page, problems = open_page(browser, base, query=f"layout=prismlayout&{query}", width=width)
            fits = page.evaluate("(() => { const v = document.querySelector('.pl-view'), b = document.querySelector('.pl-instbar').getBoundingClientRect(); return v.scrollWidth <= v.clientWidth && b.right <= innerWidth && document.documentElement.scrollWidth <= innerWidth; })()")
            assert fits, (query, width)
            page.context.close()
            assert problems == [], (query, width)


# --- instance window (SPEC.md 1.2) -------------------------------------------------------------------------------------

PRISM_TABS = ["console", "version", "mods", "resourcepacks", "shaderpacks", "notes", "worlds", "servers", "screenshots", "settings"]
VORTEX_TABS = ["overview", "health", "modpack", "performance"]
PANE_FITS = "(() => { const p = document.getElementById('pl-pane'); return p.scrollWidth <= p.clientWidth + 1 && document.documentElement.scrollWidth <= innerWidth; })()"


def test_instance_window_lists_prisms_pages_first_then_vortex_pages(browser, base):
    page, problems = open_page(browser, base, "#/instance?id=seed-1")
    assert page.locator(".pl-host-title").inner_text() == "Edit Instance (Fabric Daily)"
    assert page.locator(".pl-side-item").evaluate_all("(els) => els.map((e) => e.dataset.key.replace('instance-', ''))") == PRISM_TABS + VORTEX_TABS
    assert page.locator(".pl-side-item[data-vortex]").evaluate_all("(els) => els.map((e) => e.dataset.key.replace('instance-', ''))") == VORTEX_TABS
    assert page.locator('.pl-side-item[aria-selected="true"]').get_attribute("data-key") == "instance-console"      # Prism opens on the log
    assert page.locator(".pl-window-buttons .pl-button").evaluate_all("(els) => els.map((e) => e.dataset.key)") == ["win-launch", "win-kill", "win-close"]
    page.locator('[data-key="win-close"]').click()
    page.wait_for_timeout(500)
    assert page.evaluate("location.hash") == "#/instances"
    page.context.close()
    assert problems == []


@pytest.mark.parametrize("width", [900, 1100, 1400])
def test_every_instance_page_opens_and_fits(browser, base, width):
    page, problems = open_page(browser, base, "#/instance?id=seed-1", width=width)
    for tab in PRISM_TABS + VORTEX_TABS:
        page.locator(f'[data-key="instance-{tab}"]').click()
        page.wait_for_timeout(450)
        assert page.locator(f'#pl-pane [data-pane="{tab}"]').is_visible(), tab
        assert page.locator("#pl-pane > :not([hidden])").count() == 1, tab
        assert page.evaluate(PANE_FITS), (tab, width)
        assert page.evaluate("location.hash").endswith(f"&tab={tab}")
    assert page.locator("#packs-panel").count() <= 1          # the Packs page is in the document once at most
    page.context.close()
    assert problems == []


def test_links_from_other_pages_open_the_matching_instance_page(browser, base):
    for query, want in (("&tab=console", "console"), ("&focus=issues", "health"), ("&tab=content", "mods"), ("&tab=settings", "settings"), ("&tab=nope", "console")):
        page, problems = open_page(browser, base, f"#/instance?id=seed-1{query}")
        assert page.locator('.pl-side-item[aria-selected="true"]').get_attribute("data-key") == f"instance-{want}", query
        page.context.close()
        assert problems == []


def test_notes_are_saved_per_instance_and_the_vortex_cards_keep_their_controls(browser, base):
    page, problems = open_page(browser, base, "#/instance?id=seed-1&tab=notes")
    page.locator('[data-key="notes"]').fill("bring torches")
    page.locator('[data-key="instance-version"]').click()
    assert saved(page)["notes"] == {"seed-1": "bring torches"}
    assert page.locator('[data-key="loader-change"]').is_visible() and page.locator(".pl-table tbody tr").count() == 2
    page.locator('[data-key="instance-notes"]').click()
    assert page.locator('[data-key="notes"]').input_value() == "bring torches"
    page.locator('[data-key="notes"]').fill("")
    page.locator('[data-key="instance-settings"]').click()
    assert saved(page)["notes"] == {}
    page.context.close()
    assert problems == []


def test_instance_window_launches_and_ctrl_k_kills(browser, base):
    page, problems = open_page(browser, base)
    plain = page.evaluate("import('./js/api.js').then((m) => m.api.list_instances()).then((r) => r.instances.find((i) => i.name === 'Plain Survival').id)")
    page.evaluate("(id) => { location.hash = '#/instance?id=' + id; }", plain)      # an instance with nothing to warn about
    page.wait_for_selector('[data-key="win-launch"]')
    assert page.locator('[data-key="win-kill"]').is_disabled()
    page.locator('[data-key="win-launch"]').click()
    page.wait_for_function("!document.querySelector('[data-key=\"win-kill\"]').disabled", timeout=15000)
    assert page.locator('[data-key="win-launch"]').is_disabled()
    page.keyboard.press("Control+k")
    page.wait_for_function("document.querySelector('[data-key=\"win-kill\"]').disabled", timeout=15000)
    page.context.close()
    assert problems == []


def test_instance_window_in_other_themes(browser, base):
    for query in ("theme=light", "theme=high-contrast", "theme=glass-dark", "lite=1", "motion=reduced"):
        page, problems = open_page(browser, base, "#/instance?id=seed-1&tab=mods", query=f"layout=prismlayout&{query}", width=900)
        assert page.evaluate(PANE_FITS), query
        page.context.close()
        assert problems == [], query
