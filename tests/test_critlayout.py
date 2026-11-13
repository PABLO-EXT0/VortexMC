"""Crit layout (js/layouts/critlayout/, docs/layouts/Crit/PLAN.md): saved settings can select it, its shell (rail and header)
replaces the sidebar and top bar without losing a page or a tool, and its Home keeps every VortexMC piece."""
import json
import shutil
import subprocess

import pytest

from vortexmc.core.config import LAYOUTS, ConfigStore
from vortexmc.core.paths import ui_dir

OLD = {"version": 7, "ui": {"layout": "vortex", "nav": "sidebar", "density": "comfortable", "accent": "#123456", "radius": 9}}
ROOT = ui_dir().parents[1]


def load(tmp_path, data):
    path = tmp_path / "config.json"
    path.write_text(json.dumps(data))
    store = ConfigStore(path)
    store.load()
    return store


def test_saved_settings_select_crit_layout_and_keep_the_rest(tmp_path):
    assert "critlayout" in LAYOUTS
    ui = load(tmp_path, {**OLD, "ui": {**OLD["ui"], "layout": "critlayout"}}).get()["ui"]
    assert (ui["layout"], ui["nav"], ui["accent"], ui["radius"]) == ("critlayout", "sidebar", "#123456", 9)


@pytest.mark.skipif(shutil.which("node") is None, reason="node not installed")
def test_what_the_picker_saves_is_accepted_by_the_config_store(tmp_path):
    script = f"const m = await import({json.dumps((ui_dir() / 'js' / 'layouts' / 'registry.js').as_uri())}); console.log(JSON.stringify(m.REGISTRY));"
    res = subprocess.run(["node", "--input-type=module", "-e", script], capture_output=True, text=True)
    assert res.returncode == 0, res.stderr
    entry = next(e for e in json.loads(res.stdout) if e["id"] == "critlayout")
    assert entry["name"] == "Crit layout" and entry["look"]["accent"] == "#4ade80"      # Crit's default green (its :root tokens)
    patch = {"layout": entry["id"], "nav": entry["nav"], "density": entry["density"], "preset_id": "", **entry["look"]}   # pages/settings/layout.js
    ui = load(tmp_path, OLD).update({"ui": patch})["ui"]
    assert {k: ui[k] for k in patch} == patch


def test_the_artwork_it_ships_is_listed_and_the_pictures_exist():
    assets = ui_dir() / "assets" / "critlayout"
    assert (assets / "home-bg.webp").stat().st_size > 20000 and (assets / "pattern.svg").stat().st_size > 1000
    assert (assets / "home-bg.webp").stat().st_size < 400_000      # resized from the 1920 px original, not copied as it was


# --- in the browser (fixtures and helpers: tests/prismfx.py) --------------------------------------------------------------

from prismfx import VISIBLE, base, browser, open_page as _open  # noqa: E402,F401

FITS = "document.documentElement.scrollWidth <= innerWidth && (() => { const v = document.getElementById('view'); return v.scrollWidth <= v.clientWidth; })()"


def open_page(browser, base, route="", query="", **kw):
    return _open(browser, base, route, query=f"layout=critlayout&{query}", **kw)


def test_the_shell_replaces_the_sidebar_and_keeps_every_tool(browser, base):
    page, problems = open_page(browser, base)
    assert not page.evaluate(VISIBLE, ".sidebar") and not page.evaluate(VISIBLE, ".topbar")
    assert page.evaluate(VISIBLE, ".cr-header") and page.evaluate(VISIBLE, ".cr-rail")
    keys = page.locator(".cr-rail-item").evaluate_all("(els) => els.map((e) => e.dataset.key)")
    assert keys[:6] == ["home", "instances", "addons", "skins", "servers", "horizon"] and keys[-2:] == ["accounts", "settings"]
    assert len([k for k in keys if k.startswith("instance-")]) == 3
    for moved in ("#palette-button", "#preset-chip", "#notify", "#task-pill", "#page-title"):      # VortexMC's tools moved, none lost
        assert page.evaluate("(sel) => !!document.querySelector(sel).closest('.cr-header')", moved), moved
    box = page.evaluate("(() => { const r = document.querySelector('.cr-rail').getBoundingClientRect(), s = document.querySelector('.cr-header').getBoundingClientRect(); return [r.width, s.height]; })()")
    assert box == [80, 62]      # Crit's measures (PLAN.md section 2)
    assert page.locator(".cr-chip-type").inner_text().lower() == "offline" and page.locator(".cr-chip-name").inner_text()
    assert page.locator('.cr-rail-item[data-key="home"]').get_attribute("aria-current") == "page"
    assert page.locator('.cr-brand .brand-mark').count() == 1 and page.evaluate("['.btn-sheen', '.tilt-glare', '.glass-sheen'].every((s) => [...document.querySelectorAll(s)].every((e) => getComputedStyle(e).display === 'none'))")      # VortexMC's mark, and no hover lights
    assert page.evaluate(FITS)
    page.context.close()
    assert problems == []


def test_back_and_forward_follow_the_history(browser, base):
    page, problems = open_page(browser, base)
    back, fwd = page.locator(".cr-nav-btn").nth(0), page.locator(".cr-nav-btn").nth(1)
    assert back.is_disabled() and fwd.is_disabled()
    page.locator('.cr-rail-item[data-key="instances"]').click()
    page.wait_for_timeout(500)
    assert back.is_enabled() and fwd.is_disabled() and page.evaluate("location.hash") == "#/instances"
    back.click()
    page.wait_for_timeout(500)
    assert page.evaluate("location.hash") in ("#/", "") and fwd.is_enabled() and back.is_disabled()
    fwd.click()
    page.wait_for_timeout(500)
    assert page.evaluate("location.hash") == "#/instances"
    page.context.close()
    assert problems == []


def test_the_rail_rings_the_current_instance_and_picking_one_changes_it(browser, base):
    page, problems = open_page(browser, base)
    tiles = page.locator(".cr-rail-instances .cr-rail-item")
    assert page.locator(".cr-rail-instances .is-current").count() == 1
    other = tiles.nth(1)
    other.click()
    page.wait_for_timeout(900)
    assert other.evaluate("(e) => e.classList.contains('is-current')") and page.locator(".cr-rail-instances .is-current").count() == 1
    assert page.locator(".cr-launch-sub").inner_text().startswith(other.get_attribute("aria-label"))      # Home started again with that instance
    page.context.close()
    assert problems == []


def test_home_is_crits_arrangement_with_the_changelog_alone(browser, base):
    page, problems = open_page(browser, base)
    assert page.evaluate(VISIBLE, ".cr-card .home-log") and page.evaluate(VISIBLE, ".cr-launchbar .launch")
    assert page.locator(".cr-launchbar .launch .btn-play").inner_text().strip().lower() == "launch"
    box = page.evaluate("(() => { const r = document.querySelector('.cr-launchbar .launch').getBoundingClientRect(); return [Math.round(r.width), Math.round(r.height)]; })()")
    assert box == [390, 72]
    assert page.locator(".cr-more .tab").count() == 0 and page.evaluate("document.querySelector('.cr-more').children.length") == 1      # the card is the Changelog alone
    assert page.evaluate(FITS)
    page.context.close()
    assert problems == []


def test_launch_bar_instance_menu_lists_the_instances(browser, base):
    page, problems = open_page(browser, base)
    page.locator(".cr-launchbar .launch-pick").click()
    page.wait_for_selector(".launch-menu", timeout=5000)
    assert page.locator(".launch-menu [role=menuitemradio]").count() >= 3
    page.keyboard.press("Escape")
    page.context.close()
    assert problems == []


def test_every_route_opens_inside_the_shell_and_the_rail_marks_where_you_are(browser, base):
    page, problems = open_page(browser, base)
    marks = {"#/": "home", "#/discover": "addons", "#/servers": "servers", "#/horizon": "horizon", "#/instances": "instances", "#/skin": "skins",
             "#/trash": "settings", "#/security": "settings", "#/themelab": "settings", "#/design": "settings", "#/instance?id=seed-1": "instances", "#/packs?id=seed-1": "instances"}
    for route, key in marks.items():
        page.evaluate("(h) => { location.hash = h; }", route)
        page.wait_for_timeout(700)
        assert page.locator(".page").count() >= 1 and page.evaluate(VISIBLE, ".cr-rail"), route
        assert page.locator('.cr-rail-item[aria-current="page"]').evaluate_all("(els) => els.map((e) => e.dataset.key)") == [key], route
        assert page.evaluate(FITS), route
    page.context.close()
    assert problems == []


def test_the_layouts_own_font_is_inter_and_another_font_choice_is_kept(browser, base):
    page, problems = open_page(browser, base)
    for font, first in (("native", '"Inter"'), ("atkinson", '"Atkinson')):
        page.evaluate("(font) => import('./js/theme.js').then((m) => m.commit({ font }))", font)
        page.wait_for_timeout(300)
        assert page.evaluate("getComputedStyle(document.documentElement).getPropertyValue('--font-sans')").strip().startswith(first), font
    page.context.close()
    assert problems == []


@pytest.mark.parametrize("width", [900, 1100, 1400])
@pytest.mark.parametrize("variant", ["", "theme=light", "lite=1"])
def test_the_shell_and_home_hold_together_in_other_themes_and_widths(browser, base, width, variant):
    page, problems = open_page(browser, base, query=variant, width=width)
    assert page.evaluate(VISIBLE, ".cr-rail") and page.evaluate(VISIBLE, ".cr-launchbar .launch")
    assert page.evaluate(FITS), (width, variant)
    page.context.close()
    assert problems == []


def test_skins_opens_for_the_active_profile_(browser, base):
    page, problems = open_page(browser, base)
    assert "#/skin?id=" in page.locator('.cr-rail-item[data-key="skins"]').get_attribute("href")
    page.locator('.cr-rail-item[data-key="skins"]').click()
    page.wait_for_timeout(900)
    assert page.locator(".empty-state, .state").filter(has_text="Skin unavailable").count() == 0 and page.locator(".cr-rail-item[aria-current=page]").get_attribute("data-key") == "skins"
    page.context.close()
    assert problems == []


def test_instance_looks_are_kept_per_layout(browser, base):
    page, problems = open_page(browser, base)
    page.evaluate("import('./js/preset_engine.js').then((m) => m.bindPreset('seed-1', 'moss'))")
    page.wait_for_timeout(300)
    saved = page.evaluate("import('./js/theme.js').then((m) => m.currentUi().instance_presets)")
    assert saved == {"critlayout_seed-1": "moss"}      # not under the plain id, which is VortexMC's own layout's
    page.context.close()
    assert problems == []


def test_golden_every_route_and_every_settings_section_is_reachable(browser, base):
    """UI_INVENTORY.md section 1: every route opens inside the shell; the settings sections stay in the Settings modal's nav."""
    page, problems = open_page(browser, base)
    for route in ("#/", "#/instances", "#/discover", "#/horizon", "#/servers", "#/skin", "#/instance?id=seed-1", "#/packs?id=seed-1", "#/horizon-project", "#/design", "#/themelab", "#/trash", "#/security"):
        page.evaluate("(h) => { location.hash = h; }", route)
        page.wait_for_timeout(600)
        assert page.evaluate(VISIBLE, ".cr-rail") and page.locator(".page").count() >= 1, route
    page.evaluate("location.hash = '#/servers'")
    page.wait_for_timeout(600)
    assert page.locator("#page-title").inner_text() == "Servers"
    page.evaluate("location.hash = '#/settings'")
    page.wait_for_selector("dialog.cr-modal .set-nav-item", timeout=8000)
    sections = page.locator("dialog.cr-modal .set-nav-item").evaluate_all("(els) => els.map((e) => e.dataset.section)")
    assert sections == ["general", "personalization", "themes", "credits", "downloads", "storage", "security", "updates"]
    for section in sections:      # each one opens its own page of controls
        page.locator(f'dialog.cr-modal .set-nav-item[data-section="{section}"]').click()
        page.wait_for_timeout(250)
        assert page.locator("dialog.cr-modal .setting, dialog.cr-modal .card").count() > 0, section
    page.context.close()
    assert problems == []
