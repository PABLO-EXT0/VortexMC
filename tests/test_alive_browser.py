"""P3 alive layer in headless Chromium (mock backend): pointer effects, Lite, reduced motion, sounds wiring, Settings and
the gallery tab. The ambient canvas and auto-degrade are gone (static backdrop: test_backdrop_glass.py). Skipped without Chromium."""
import pytest

from vortexmc.core.paths import ui_dir

UI = ui_dir()
playwright = pytest.importorskip("playwright.sync_api")

ROOT = "(() => { const d = document.documentElement.dataset; return { fx: d.fx, tr: d.transparency }; })()"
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
    from vortexmc.core.uiserver import UIServer
    server = UIServer(UI)
    url = server.start()
    yield url
    server.stop()


def open_page(browser, base, query="", route="#/instances", **ctx):
    page = browser.new_page(bypass_csp=True, viewport={"width": 1100, "height": 820}, **ctx)
    problems = []
    page.on("console", lambda m: problems.append(m.text) if m.type == "error" else None)
    page.on("pageerror", lambda e: problems.append(str(e)))
    page.goto(f"{base}/?mock=1{query}{route}")
    page.wait_for_selector(".page")
    page.wait_for_timeout(900)
    return page, problems


def test_lite_and_reduced_motion_turn_pointer_effects_off_and_nothing_paints_behind_the_app(browser, base):
    for query, fx in (("", "on"), ("&lite=1", "off"), ("&motion=reduced", "off")):
        page, problems = open_page(browser, base, query)
        assert page.evaluate(ROOT)["fx"] == fx, query
        assert page.locator(".ambient, canvas.ambient").count() == 0
        page.close()
        assert problems == []


def test_pointer_effects_stay_within_limits_and_let_go(browser, base):
    page, problems = open_page(browser, base, route="#/design?tab=alive")
    card = page.locator(".gx-tilt").bounding_box()
    page.mouse.move(card["x"] + card["width"] * 0.9, card["y"] + card["height"] * 0.12)
    page.wait_for_timeout(500)
    tf = page.evaluate("document.querySelector('.gx-tilt').style.transform")
    angles = [abs(float(a)) for a in __import__("re").findall(r"rotate[XY]\((-?[\d.]+)deg\)", tf)]
    assert angles and max(angles) <= 4.01
    btn = page.locator(".gx-alive-row .btn-primary").bounding_box()
    page.mouse.move(btn["x"] + btn["width"] - 4, btn["y"] + 4)
    page.wait_for_timeout(600)
    dx, dy = page.evaluate("document.querySelector('.gx-alive-row .btn-primary').style.translate.split(' ').map(parseFloat)")
    assert 0 < (dx * dx + dy * dy) ** 0.5 <= 4.01
    assert page.locator(".gx-alive-row .btn-primary > .btn-sheen").count() == 1
    page.mouse.move(5, 790)
    page.wait_for_timeout(900)
    assert page.evaluate("[document.querySelector('.gx-tilt').style.transform, document.querySelector('.gx-alive-row .btn-primary').style.translate]") == ["", ""]
    page.close()
    assert problems == []


def test_the_pointer_effects_switch_turns_them_off_and_back_on(browser, base):
    page, problems = open_page(browser, base, route="#/settings?section=motion")
    assert page.evaluate(ROOT)["fx"] == "on"
    switch = page.get_by_role("switch", name="Pointer effects")
    assert switch.is_checked()
    switch.click(force=True)
    page.wait_for_function("document.documentElement.dataset.fx === 'off'", timeout=3000)
    assert not page.get_by_role("switch", name="Pointer effects").is_checked()
    page.get_by_role("switch", name="Pointer effects").click(force=True)
    page.wait_for_function("document.documentElement.dataset.fx === 'on'", timeout=3000)
    page.close()
    assert problems == []
    page, problems = open_page(browser, base, "&fx=0")
    assert page.evaluate(ROOT)["fx"] == "off"
    page.close()
    assert problems == []


def test_settings_section_and_gallery_tab(browser, base):
    page, problems = open_page(browser, base, route="#/settings?section=motion")
    text = page.inner_text("#view")
    for label in ("Motion and effects", "Pointer effects", "Interface sounds"):
        assert label in text, label
    for gone in ("Ambient light", "Cursor spotlight", "Turn effects down when things get slow"):
        assert gone not in text, gone
    page.evaluate("location.hash = '#/design?tab=alive'")
    page.wait_for_timeout(900)
    assert page.locator(".gx-tilt").count() == 1
    page.close()
    assert problems == []


def test_the_system_reduce_motion_wish_can_be_overridden(browser, base):
    # Windows' Animation effects switch reaches the webview as prefers-reduced-motion. The player model ignores it (as
    # Crit Launcher's did) and keeps walking; pointer effects follow it by default, and the player can keep them anyway.
    page, problems = open_page(browser, base, "&seed=1", "#/", reduced_motion="reduce")
    page.wait_for_selector(".scene-stage[data-render=model]", timeout=8000)
    assert page.evaluate(ROOT)["fx"] == "off"
    page.evaluate("location.hash = '#/settings?section=motion'")
    page.wait_for_selector("text=Your system asks for less motion", timeout=4000)
    page.get_by_role("switch", name="Follow the system's reduce-motion setting").click(force=True)
    page.wait_for_function("document.documentElement.dataset.fx === 'on'", timeout=3000)
    page.close()
    assert problems == []
    page, problems = open_page(browser, base, "&seed=1&motion=reduced", "#/")         # VortexMC's own Reduce motion still stops it
    page.wait_for_selector(".scene-stage[data-render]", timeout=6000)
    assert page.get_attribute(".scene-stage", "data-render") == "flat"
    page.close()
    assert problems == []
