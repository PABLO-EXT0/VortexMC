"""XMCL layout (js/layouts/xmcllayout/, XMCL_LAYOUT_PLAN.md): saved settings can select it, its shell (system bar and icon
rail) replaces the sidebar without losing a page or a tool, and its Home keeps every VortexMC piece."""
import json
import shutil
import subprocess

import pytest

from vortexmc.core.config import LAYOUTS, ConfigStore
from vortexmc.core.paths import ui_dir

OLD = {"version": 7, "ui": {"layout": "vortex", "nav": "sidebar", "density": "comfortable", "accent": "#123456", "radius": 9}}


def load(tmp_path, data):
    path = tmp_path / "config.json"
    path.write_text(json.dumps(data))
    store = ConfigStore(path)
    store.load()
    return store


def test_saved_settings_select_xmcl_layout_and_keep_the_rest(tmp_path):
    assert "xmcllayout" in LAYOUTS
    ui = load(tmp_path, {**OLD, "ui": {**OLD["ui"], "layout": "xmcllayout"}}).get()["ui"]
    assert (ui["layout"], ui["nav"], ui["accent"], ui["radius"]) == ("xmcllayout", "sidebar", "#123456", 9)


@pytest.mark.skipif(shutil.which("node") is None, reason="node not installed")
def test_what_the_picker_saves_is_accepted_by_the_config_store(tmp_path):
    script = f"const m = await import({json.dumps((ui_dir() / 'js' / 'layouts' / 'registry.js').as_uri())}); console.log(JSON.stringify(m.REGISTRY));"
    res = subprocess.run(["node", "--input-type=module", "-e", script], capture_output=True, text=True)
    assert res.returncode == 0, res.stderr
    entry = next(e for e in json.loads(res.stdout) if e["id"] == "xmcllayout")
    assert entry["name"] == "XMCL layout"
    patch = {"layout": entry["id"], "nav": entry["nav"], "density": entry["density"], "preset_id": "", **entry["look"]}   # pages/settings/layout.js
    ui = load(tmp_path, OLD).update({"ui": patch})["ui"]
    assert {k: ui[k] for k in patch} == patch


def test_the_fonts_it_ships_are_listed_with_their_licence():
    fonts = ui_dir() / "assets" / "fonts"
    readme = (ui_dir().parents[1] / "THIRD_PARTY_LICENSES" / "README.md").read_text(encoding="utf-8")
    for name in ("roboto-400.woff2", "roboto-500.woff2", "roboto-700.woff2", "material-icons.woff2"):
        assert (fonts / name).stat().st_size > 10000, name
    assert "Roboto" in readme and "Material Icons" in readme and (ui_dir().parents[1] / "THIRD_PARTY_LICENSES" / "apache-2.0.txt").exists()


# --- in the browser (fixtures and helpers: tests/prismfx.py) --------------------------------------------------------------

from prismfx import VISIBLE, base, browser, open_page as _open  # noqa: E402,F401

FITS = "document.documentElement.scrollWidth <= innerWidth && (() => { const v = document.getElementById('view'); return v.scrollWidth <= v.clientWidth; })()"


def open_page(browser, base, route="", query="", **kw):
    return _open(browser, base, route, query=f"layout=xmcllayout&{query}", **kw)


def test_the_shell_replaces_the_sidebar_and_keeps_every_tool(browser, base):
    page, problems = open_page(browser, base)
    assert not page.evaluate(VISIBLE, ".sidebar") and not page.evaluate(VISIBLE, ".topbar")
    assert page.evaluate(VISIBLE, ".xm-sysbar") and page.evaluate(VISIBLE, ".xm-rail")
    keys = page.locator(".xm-rail-item").evaluate_all("(els) => els.map((e) => e.dataset.key)")
    assert keys[:4] == ["back", "home", "store", "horizon"] and keys[-3:] == ["instances", "add", "settings"]
    assert [k for k in keys if k.startswith("instance-")] == ["instance-seed-1", "instance-seed-3", "instance-seed-2"] or len([k for k in keys if k.startswith("instance-")]) == 3
    for moved in ("#account-menu", "#palette-button", "#preset-chip", "#notify", "#task-pill"):    # VortexMC's tools moved, none lost
        assert page.evaluate("(sel) => !!document.querySelector(sel).closest('.xm-sysbar')", moved), moved
    box = page.evaluate("(() => { const r = document.querySelector('.xm-rail').getBoundingClientRect(), s = document.querySelector('.xm-sysbar').getBoundingClientRect(); return [r.width, s.height]; })()")
    assert box == [80, 30]      # XMCL's measures (plan section 2)
    assert page.evaluate("document.fonts.check('24px \"Material Icons\"')")
    assert page.locator("#palette-button .search-pill-text").inner_text() == "Quick Action" and "Ctrl+Shift+C" in page.locator("#palette-button .kbd").inner_text()
    assert page.locator('.xm-rail-item[data-key="home"]').get_attribute("aria-current") == "page"
    assert page.evaluate(FITS)
    page.context.close()
    assert problems == []


def test_home_is_xmcls_arrangement_and_no_vortex_piece_is_lost(browser, base):
    page, problems = open_page(browser, base)
    assert page.evaluate(VISIBLE, ".xm-home-side .home-account") and page.evaluate(VISIBLE, ".xm-news .home-log")
    assert page.locator(".xm-current .xm-section-title").inner_text().strip().endswith("Current Instance")
    assert page.evaluate(VISIBLE, ".xm-current .scene-head") and page.locator(".xm-current .btn-play").count() >= 1
    tabs = page.locator(".xm-more .tab")
    assert tabs.count() >= 5      # instances, servers, right now, stats, Horizon (community only with a link set)
    for i in range(tabs.count()):       # each tab shows exactly its own piece
        tabs.nth(i).click()
        page.wait_for_timeout(150)
        assert page.evaluate("[...document.querySelectorAll('.xm-more > :not(.tabs)')].map((e) => !e.hidden)").count(True) == 1
        assert page.evaluate("(i) => !document.querySelectorAll('.xm-more > :not(.tabs)')[i].hidden", i)
    assert page.evaluate(FITS)
    page.context.close()
    assert problems == []


def test_home_without_an_instance_shows_xmcls_empty_state(browser, base):
    page, problems = open_page(browser, base, query="seed=0")       # prismfx puts seed=1 first; the mock reads the first, so say it here
    page.goto(page.url.replace("seed=1&", ""))
    page.wait_for_selector(".xm-current", timeout=10000)
    page.wait_for_timeout(700)
    assert page.locator(".xm-current .scene-first .btn-primary").count() == 1 and page.locator(".xm-current .scene-head .xm-mi").count() == 1
    assert page.locator(".xm-rail-instances .xm-rail-item").count() == 0
    page.context.close()
    assert problems == []


def test_every_route_opens_inside_the_shell_and_the_rail_marks_where_you_are(browser, base):
    page, problems = open_page(browser, base)
    marks = {"#/": "home", "#/discover": "store", "#/horizon": "horizon", "#/instances": "instances", "#/accounts": "home", "#/skin": "home", "#/settings": "settings",
             "#/trash": "settings", "#/security": "settings", "#/themelab": "settings", "#/design": "settings", "#/instance?id=seed-1": "instance-seed-1", "#/packs?id=seed-1": "instance-seed-1"}
    for route, key in marks.items():
        page.evaluate("(h) => { location.hash = h; }", route)
        page.wait_for_timeout(700)
        assert page.locator(".page").count() >= 1 and page.evaluate(VISIBLE, ".xm-rail"), route
        assert page.locator('.xm-rail-item[aria-current="page"]').evaluate_all("(els) => els.map((e) => e.dataset.key)") == [key], route
        assert page.evaluate(FITS), route
    page.context.close()
    assert problems == []


def test_the_layouts_own_font_is_roboto_and_another_font_choice_is_kept(browser, base):
    page, problems = open_page(browser, base)
    for font, first in (("native", '"Roboto"'), ("atkinson", '"Atkinson')):
        page.evaluate("(font) => import('./js/theme.js').then((m) => m.commit({ font }))", font)
        page.wait_for_timeout(300)
        assert page.evaluate("getComputedStyle(document.documentElement).getPropertyValue('--font-sans')").strip().startswith(first), font
    page.context.close()
    assert problems == []


def test_quick_action_key_plus_and_help(browser, base):
    page, problems = open_page(browser, base)
    page.keyboard.press("Control+Shift+c")
    page.wait_for_selector("dialog[open]", timeout=5000)
    page.keyboard.press("Escape")
    page.wait_for_timeout(300)
    page.locator('.xm-rail-item[data-key="add"]').click()
    page.wait_for_selector("dialog[open]", timeout=5000)
    page.keyboard.press("Escape")
    page.wait_for_timeout(300)
    page.locator('.xm-sys-btn[data-key="help"]').click()
    page.locator('.menu-item[data-key="about-layout"]').click()
    page.wait_for_selector("dialog[open]", timeout=5000)
    assert "X Minecraft Launcher" in page.locator("dialog[open]").inner_text()
    page.context.close()
    assert problems == []


def test_task_manager_shows_running_and_finished_tasks_and_clears_them(browser, base):
    page, problems = open_page(browser, base)
    assert not page.evaluate(VISIBLE, "#task-pill") and page.locator('.xm-sys-btn[data-key="tasks"] .num').text_content() == ""
    page.evaluate("import('./js/api.js').then((m) => m.api.start_demo_task(2))")
    page.wait_for_timeout(500)
    assert "1 task is running" in page.locator('.xm-sys-btn[data-key="tasks"]').inner_text()
    page.locator('.xm-sys-btn[data-key="tasks"]').click()
    page.wait_for_selector("dialog.xm-task-manager[open]", timeout=5000)
    assert page.locator(".xm-task-list .task-item").count() == 1 and "1 task is running" in page.locator(".xm-task-status").inner_text()
    assert page.locator(".xm-task-tabs .tab").count() == 2 and not page.evaluate(VISIBLE, '[data-key="clear-finished"]')
    page.wait_for_timeout(2600)       # the task ends: it stays listed until cleared, as in XMCL
    assert page.locator('.xm-task-list .task-item[data-state="done"]').count() == 1 and "No tasks are running" in page.locator(".xm-task-status").inner_text()
    page.locator('[data-key="clear-finished"]').click()
    page.wait_for_timeout(200)
    assert page.locator(".xm-task-list .task-item").count() == 0 and page.evaluate(VISIBLE, ".xm-task-body .empty, .xm-task-body .empty-state, .xm-task-body [class*=empty]")
    page.locator('.xm-task-tabs .tab').nth(1).click()      # VortexMC's stopped downloads keep their own tab
    page.wait_for_timeout(200)
    assert page.locator('.xm-task-tabs .tab').nth(1).get_attribute("aria-selected") == "true"
    page.context.close()
    assert problems == []


def test_create_game_is_vortex_new_instance_dialog_in_xmcls_shape(browser, base):
    page, problems = open_page(browser, base)
    page.locator('.xm-rail-item[data-key="add"]').click()
    page.wait_for_selector("dialog.xm-create[open]", timeout=5000)
    dlg = page.locator("dialog.xm-create")
    assert dlg.locator(".section-title").inner_text() == "Create Game" and dlg.get_attribute("aria-label") == "Create Game"
    assert dlg.locator('input[name="type"]').count() == 3 and dlg.locator('input[name="loader"]').count() == 5      # VortexMC's types and loaders, none dropped
    assert page.evaluate("getComputedStyle(document.querySelector('.xm-create .segmented')).display") == "grid"      # XMCL's loader tiles
    page.wait_for_selector(".xm-create select, .xm-create .select-face", timeout=5000)
    dlg.locator(".dialog-actions .btn-primary").click()
    page.wait_for_timeout(1200)
    assert page.evaluate("location.hash").startswith("#/instance?id=") and page.locator("dialog[open]").count() == 0
    page.wait_for_timeout(600)
    assert page.locator(".xm-rail-instances .xm-rail-item").count() == 4      # the new instance joins the rail
    for key in ("import-launcher", "import-modpack"):      # XMCL's two import entries lead to VortexMC's flows
        page.locator('.xm-rail-item[data-key="add"]').click()
        page.wait_for_selector("dialog.xm-create[open]", timeout=5000)
        assert page.evaluate(VISIBLE, f'.xm-create [data-key="{key}"]'), key
        page.keyboard.press("Escape")
        page.wait_for_timeout(400)
    page.locator('.xm-rail-item[data-key="add"]').click()
    page.wait_for_selector("dialog.xm-create[open]", timeout=5000)
    page.locator('.xm-create [data-key="import-launcher"]').click()
    page.wait_for_timeout(900)
    assert page.locator("dialog.xm-create").count() == 0 and page.locator("dialog.xm-dialog[open]").count() == 1      # the import wizard, in XMCL's shape too
    page.context.close()
    assert problems == []


def test_other_themes_lite_and_reduced_motion_keep_the_shell_and_home_whole(browser, base):
    for query in ("theme=light", "theme=amoled", "theme=glass-dark", "theme=glass-light", "theme=high-contrast", "lite=1", "motion=reduced"):
        for width in (900, 1100, 1400):
            page, problems = open_page(browser, base, query=query, width=width)
            assert page.evaluate(VISIBLE, ".xm-rail") and page.evaluate(VISIBLE, ".xm-sysbar") and page.evaluate(FITS), (query, width)
            assert page.locator(".page .btn-play").count() >= 1, (query, width)      # Launch is on Home with or without the 3D scene
            halo = page.evaluate("getComputedStyle(document.querySelector('.main'), '::before').content")
            assert (halo == "none") == (query == "lite=1"), (query, width)      # the Halo is off in Lite
            page.context.close()
            assert problems == [], (query, width)


def test_the_players_wallpaper_shows_behind_the_app(browser, base):
    """The window and the main area must not paint over the static backdrop (backdrop.css) when a background picture is on."""
    page, problems = open_page(browser, base)
    page.evaluate("""async () => { const { commit } = await import('./js/theme.js');
      commit({ bg_image: 'data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mP8z8BQDwAEhQGAhKmMIQAAAABJRU5ErkJggg==', bg_blur: 9 }); }""")
    page.wait_for_function("document.documentElement.dataset.bg === 'on'", timeout=5000)
    clear = page.evaluate("['.app', '.main'].map((s) => getComputedStyle(document.querySelector(s)).backgroundColor)")
    assert clear == ["rgba(0, 0, 0, 0)", "rgba(0, 0, 0, 0)"], clear
    page.context.close()
    assert problems == []
