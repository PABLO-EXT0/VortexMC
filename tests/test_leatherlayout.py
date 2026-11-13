"""Leather layout (js/layouts/leatherlayout/, docs/layouts/Leather/PLAN.md): saved settings can select it, its shell (bar and rail)
replaces the sidebar and top bar without losing a page or a tool, Home is the picture with the Launch dock, and Horizon is a tab of Servers."""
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


def test_saved_settings_select_leather_layout_and_keep_the_rest(tmp_path):
    assert "leatherlayout" in LAYOUTS
    ui = load(tmp_path, {**OLD, "ui": {**OLD["ui"], "layout": "leatherlayout"}}).get()["ui"]
    assert (ui["layout"], ui["nav"], ui["accent"], ui["radius"]) == ("leatherlayout", "sidebar", "#123456", 9)


@pytest.mark.skipif(shutil.which("node") is None, reason="node not installed")
def test_what_the_picker_saves_is_accepted_by_the_config_store(tmp_path):
    script = f"const m = await import({json.dumps((ui_dir() / 'js' / 'layouts' / 'registry.js').as_uri())}); console.log(JSON.stringify(m.REGISTRY));"
    res = subprocess.run(["node", "--input-type=module", "-e", script], capture_output=True, text=True)
    assert res.returncode == 0, res.stderr
    entry = next(e for e in json.loads(res.stdout) if e["id"] == "leatherlayout")
    assert entry["name"] == "Leather layout" and entry["look"]["accent"] == "#e8e8ea"      # Crit's White preset, which Leather switches to
    patch = {"layout": entry["id"], "nav": entry["nav"], "density": entry["density"], "preset_id": "", **entry["look"]}
    ui = load(tmp_path, OLD).update({"ui": patch})["ui"]
    assert {k: ui[k] for k in patch} == patch


def test_the_picture_it_ships_exists_and_is_credited():
    pic = ui_dir() / "assets" / "leatherlayout" / "home-bg.webp"
    assert 20000 < pic.stat().st_size < 400_000
    credits = ui_dir().parents[1] / "docs" / "layouts" / "Leather" / "credits.md"
    if credits.exists():      # docs/ is not in every checkout
        assert "home-bg.webp" in credits.read_text(encoding="utf-8")


from prismfx import VISIBLE, base, browser, open_page as _open  # noqa: E402,F401

FITS = "document.documentElement.scrollWidth <= innerWidth && (() => { const v = document.getElementById('view'); return v.scrollWidth <= v.clientWidth; })()"


def open_page(browser, base, route="", query="", **kw):
    return _open(browser, base, route, query=f"layout=leatherlayout&{query}", **kw)


def test_the_shell_replaces_the_sidebar_and_keeps_every_tool(browser, base):
    page, problems = open_page(browser, base, width=1514, height=900)
    assert not page.evaluate(VISIBLE, ".sidebar") and not page.evaluate(VISIBLE, ".topbar")
    keys = page.locator(".lr-item").evaluate_all("(els) => els.map((e) => e.dataset.key)")
    assert keys == ["home", "instances", "addons", "servers", "skins", "horizon", "settings"]
    for moved in ("#palette-button", "#preset-chip", "#notify", "#task-pill", "#page-title"):      # VortexMC's tools moved, none lost
        assert page.evaluate("(sel) => !!document.querySelector(sel).closest('.lr-bar')", moved), moved
    box = page.evaluate("(() => { const r = document.querySelector('.lr-rail').getBoundingClientRect(), b = document.querySelector('.lr-bar').getBoundingClientRect(); return [r.width, b.height, r.top]; })()")
    assert box == [208, 48, 48]      # Leather's measures (PLAN.md section 3)
    pitch = page.evaluate("(() => { const a = [...document.querySelectorAll('.lr-item')]; return a[1].getBoundingClientRect().top - a[0].getBoundingClientRect().top; })()")
    assert pitch == 54
    assert page.locator('.lr-item[data-key="home"]').get_attribute("aria-current") == "page"
    assert page.locator(".lr-tag").count() == 0      # the style tag was removed on request
    tool = page.evaluate("(() => { const b = document.querySelector('.lr-bar').getBoundingClientRect(), i = document.querySelector('#task-pill .task-pill-icon svg'); const r = i.getBoundingClientRect(); return Math.abs((r.top + r.bottom) / 2 - (b.top + b.bottom) / 2); })()")
    assert tool <= 1.5      # the downloads button is centred in the bar
    assert page.evaluate(FITS)
    page.context.close()
    assert problems == []


def test_home_is_the_picture_with_the_launch_dock_and_an_upward_menu(browser, base):
    page, problems = open_page(browser, base, width=1514, height=900)
    size = page.evaluate("(() => { const r = document.querySelector('.lr-launch .launch').getBoundingClientRect(); return [r.width, r.height, innerWidth - r.right, innerHeight - r.bottom]; })()")
    assert size == [242, 57, 40, 40]
    assert page.locator(".scene, .cr-card, .cr-launchbar").count() == 0      # no player, no card
    page.locator(".lr-launch .launch-pick").click()
    page.wait_for_selector(".launch-menu")
    page.wait_for_timeout(500)      # the menu grows out of the button: measure it settled
    rects = page.evaluate("(() => { const m = document.querySelector('.launch-menu').getBoundingClientRect(), b = document.querySelector('.lr-launch .launch').getBoundingClientRect(); return [m.bottom, b.top, m.top]; })()")
    assert rects[0] <= rects[1] + 1, rects      # opens above the button, never over it
    page.context.close()
    assert problems == []


def test_horizon_is_its_own_rail_item_with_the_runtime_and_the_mods(browser, base):
    page, problems = open_page(browser, base, width=1280, height=820)
    keys = page.locator(".lr-item").evaluate_all("(els) => els.map((e) => e.dataset.key)")
    assert keys[-2:] == ["horizon", "settings"]      # the last page item, then Settings at the bottom
    page.locator('.lr-item[data-key="horizon"]').click()
    page.wait_for_selector(".lr-hz-mods", timeout=8000)
    assert page.locator('.lr-item[data-key="horizon"]').get_attribute("aria-current") == "page"
    assert page.locator('.lr-item[data-key="servers"]').get_attribute("aria-current") == "false"
    assert page.locator(".hz-plate").count() == 1      # install, check for a build, prepare again
    mods = page.locator(".lr-hz-mods").inner_text()      # the seed has no Horizon instance: the card says so; with one, its row has Mods and native build and Browse
    assert "Horizon mods" in mods and ("No Horizon instance" in mods or "Mods and native build" in mods)
    page.context.close()
    assert problems == []


def test_golden_every_route_and_every_settings_section_is_reachable(browser, base):
    page, problems = open_page(browser, base)
    for route in ("#/", "#/instances", "#/discover", "#/horizon", "#/servers", "#/skin", "#/instance?id=seed-1", "#/packs?id=seed-1", "#/horizon-project", "#/design", "#/themelab", "#/trash", "#/security"):
        page.evaluate("(h) => { location.hash = h; }", route)
        page.wait_for_timeout(600)
        assert page.evaluate(VISIBLE, ".lr-rail") and page.locator(".page").count() >= 1, route
    page.evaluate("location.hash = '#/settings'")
    page.wait_for_selector("dialog.cr-modal .set-nav-item", timeout=8000)
    sections = page.locator("dialog.cr-modal .set-nav-item").evaluate_all("(els) => els.map((e) => e.dataset.section)")
    assert sections == ["general", "personalization", "themes", "credits", "downloads", "storage", "security", "updates"]
    page.locator('dialog.cr-modal .set-nav-item[data-section="credits"]').click()
    page.wait_for_timeout(250)
    assert "Leather" in page.locator("dialog.cr-modal").inner_text()      # the picture's credit
    page.context.close()
    assert problems == []
