"""P6 in headless Chromium (mock backend): the Instances page and the instance page's tabs."""
import json
import subprocess

import pytest

from vortexmc.core.paths import ui_dir
from vortexmc.core.uiserver import UIServer

playwright = pytest.importorskip("playwright.sync_api")


@pytest.fixture(scope="module")
def browser():
    with playwright.sync_playwright() as p:
        try:
            b = p.chromium.launch()
        except Exception as e:  # noqa: BLE001
            pytest.skip(f"chromium unavailable: {e}")
        yield b
        b.close()


@pytest.fixture(scope="module")
def base():
    server = UIServer(ui_dir())
    yield server.start()
    server.stop()


def open_app(browser, base, route, query="seed=many&skin=0&ambient=0", width=1400, height=800):
    page = browser.new_page(viewport={"width": width, "height": height})
    problems = []
    page.on("console", lambda m: problems.append(m.text) if m.type == "error" else None)
    page.on("pageerror", lambda e: problems.append(str(e)))
    page.goto(f"{base}/?mock=1&{query}#{route}")
    page.wait_for_selector(".page", timeout=8000)
    return page, problems


TAB = "#/instance?id=seed-4&tab="
cards = "document.querySelectorAll('.instance-card').length"


def test_search_filter_and_sort_move_the_same_cards(browser, base):
    page, problems = open_app(browser, base, "/instances")
    page.wait_for_selector(".instance-card")
    assert page.evaluate(cards) == 10
    first = page.locator(".instance-card").first.get_attribute("data-flip")
    page.evaluate("document.querySelector('.instance-card').dataset.mark = 'kept'")
    page.fill("[data-key='instances-search']", "horizon")
    page.wait_for_function(f"{cards} === 2")
    assert "2 of 10" in page.locator(".inst-head").inner_text()
    page.fill("[data-key='instances-search']", "nothing like this")
    page.wait_for_selector(".empty:has-text('No instance matches')")
    page.get_by_role("button", name="Clear filters").click()
    page.wait_for_function(f"{cards} === 10")
    assert page.locator("[data-mark='kept']").get_attribute("data-flip") == first
    page.get_by_role("button", name="Vanilla").click()
    page.wait_for_function(f"{cards} === 3")
    assert not problems
    page.close()


def test_view_and_sort_are_saved(browser, base):
    page, _ = open_app(browser, base, "/instances")
    page.wait_for_selector(".instance-card")
    page.locator(".inst-head-acts .segment").nth(1).click()
    page.wait_for_selector(".inst-grid[data-view='list']")
    page.select_option("[data-key='instances-sort']", "name")
    page.wait_for_function("window.pywebview.api.get_config().then((r) => r.data.ui.instances_view === 'list' && r.data.ui.instances_sort === 'name')", timeout=3000)
    assert page.locator(".instance-card h3").first.text_content() == "Beta Nostalgia"
    page.close()


def test_play_runs_through_the_card_states(browser, base):
    page, problems = open_app(browser, base, "/instances")
    card = page.locator(".instance-card[data-flip='seed-5']")
    card.locator(".btn-play").click()
    page.wait_for_selector(".instance-card[data-flip='seed-5'][data-status='preparing']")
    page.wait_for_selector(".instance-card[data-flip='seed-5'][data-status='running'] .live-glow", timeout=8000)
    assert card.locator(".inst-progress").is_hidden()
    card.locator(".btn-play").click()
    page.wait_for_function("!document.querySelector(\".instance-card[data-flip='seed-5'] .live-glow\")", timeout=6000)
    assert not problems
    page.close()


def test_the_empty_page_offers_both_ways_in(browser, base):
    page, _ = open_app(browser, base, "/instances", query="skin=0&ambient=0")
    page.wait_for_selector(".empty:has-text('No instances yet')")
    assert page.get_by_role("button", name="New instance").count() == 1
    page.get_by_role("button", name="Import").click()
    assert page.get_by_role("menuitem", name="Import from a launcher").count() == 1
    page.close()


def test_tabs_keep_the_url_and_the_page(browser, base):
    page, problems = open_app(browser, base, TAB[1:])
    page.wait_for_selector(".inst-plate")
    page.evaluate("document.querySelector('.inst-plate').dataset.mark = 'same'")
    for tab, mark in (("Content", ".mods-card"), ("Worlds", ".worlds-card"), ("Screenshots", ".shots-card"), ("Console", ".inst-console"), ("Health", ".issues-card"), ("Settings", ".inst-sheet")):
        page.get_by_role("tab", name=tab).click()
        page.wait_for_selector(mark)
        assert page.locator("[data-mark='same']").count() == 1
    assert page.evaluate("location.hash").endswith("tab=settings")
    assert page.locator(".inst-panel > :not([hidden])").count() == 1
    assert not problems
    page.close()


@pytest.mark.parametrize("focus,mark", [("console", ".inst-console"), ("issues", ".issues-card")])
def test_old_focus_links_land_on_the_tab(browser, base, focus, mark):
    page, _ = open_app(browser, base, f"/instance?id=seed-4&focus={focus}")
    page.wait_for_selector(f"{mark}:visible")
    page.close()


def test_a_horizon_instance_has_the_same_model_with_worlds_but_no_servers(browser, base):
    page, problems = open_app(browser, base, "/instance?id=seed-10")
    page.wait_for_selector(".inst-plate")
    names = page.locator(".inst-tabs .tab").all_inner_texts()
    assert [n.split("\n")[0] for n in names] == ["Overview", "Mods", "Worlds", "Screenshots", "Console", "Health", "Settings", "Appearance"]
    page.click("[data-key='instance-worlds']")
    page.wait_for_selector(".worlds-card .world-row")
    assert page.locator(".servers-card").count() == 0 and not page.get_by_role("button", name="Back up instance").count()
    assert not problems
    page.close()


def test_a_plain_instance_offers_a_loader_and_the_drawer_applies_it(browser, base):
    page, problems = open_app(browser, base, "/instance?id=seed-5&tab=mods")
    page.wait_for_selector(".empty:has-text('plain Minecraft')")
    page.get_by_role("button", name="Choose a loader").first.click()
    page.wait_for_timeout(450)
    page.locator(".dialog .segment", has_text="Fabric").click()
    page.wait_for_function("!document.querySelector('[data-key=\"loader-apply\"]').disabled", timeout=5000)
    page.click("[data-key='loader-apply']")
    page.wait_for_selector(".mods-card", timeout=8000)
    assert "Fabric" in page.locator(".inst-plate-sub").inner_text()
    assert not problems
    page.close()


def test_a_setting_that_saves_shows_on_the_plate(browser, base):
    page, _ = open_app(browser, base, TAB[1:] + "settings")
    page.wait_for_selector(".inst-sheet")
    page.fill("[data-key='instance-name']", "Renamed pack")
    page.keyboard.press("Tab")
    page.wait_for_function("document.querySelector('.inst-name').textContent === 'Renamed pack'")
    assert "Default" == page.locator("[data-key='instance-width']").get_attribute("placeholder")
    page.close()


def test_skylines_are_stable_and_differ():
    code = f"""
import {{ skylineShape }} from {json.dumps((ui_dir() / 'js/components/skyline.js').as_uri())};
const a = skylineShape('one'), b = skylineShape('one'), c = skylineShape('two');
console.log(JSON.stringify({{ same: a.far === b.far && a.near === b.near, differ: a.far !== c.far, light: a.light }}));"""
    out = subprocess.run(["node", "--input-type=module", "-e", code], capture_output=True, text=True, check=True)
    res = json.loads(out.stdout)
    assert res["same"] and res["differ"] and res["light"]["x"] > 0


def test_nothing_scrolls_sideways(browser, base):
    for width in (900, 1100, 1400):
        page, _ = open_app(browser, base, "/instances", width=width)
        page.wait_for_selector(".instance-card")
        routes = ["#/instances"] + [TAB + t for t in ("overview", "mods", "worlds", "screenshots", "console", "health", "settings")]
        for route in routes:
            page.evaluate("(r) => { location.hash = r; }", route)
            page.wait_for_timeout(350)
            assert page.evaluate("(() => { const v = document.getElementById('view'); return v.scrollWidth - v.clientWidth; })()") <= 0, (width, route)
        page.close()
