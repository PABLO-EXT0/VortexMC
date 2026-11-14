"""The five layouts x the six base themes: each combination boots, shows Home, the instance list and Settings with no console
error and no sideways scroll, and carries the layout and theme on <html>. A smoke matrix: the per-layout tests go deeper.
Runs against whichever backend serves the UI (mock backend); VX_BACKEND=rust serves it from the Rust binary."""
import pytest

from vortexmc.core.paths import ui_dir
from vortexmc.core.uiserver import UIServer

playwright = pytest.importorskip("playwright.sync_api")
LAYOUTS = ("vortex", "prismlayout", "xmcllayout", "critlayout", "leatherlayout")
THEMES = ("dark", "light", "amoled", "glass-dark", "glass-light", "high-contrast")
ROUTES = ("#/", "#/instances", "#/settings")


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


@pytest.mark.parametrize("theme", THEMES)
@pytest.mark.parametrize("layout", LAYOUTS)
def test_layout_and_theme_boot_and_render(browser, base, layout, theme):
    ctx = browser.new_context(viewport={"width": 1280, "height": 820}, bypass_csp=True)
    page = ctx.new_page()
    problems = []
    page.on("console", lambda m: problems.append(m.text) if m.type == "error" else None)
    page.on("pageerror", lambda e: problems.append(str(e)))
    page.goto(f"{base}/?mock=1&seed=1&servers=seed&skin=0&layout={layout}&theme={theme}#/")
    for route in ROUTES:
        page.evaluate(f"location.hash = {route!r}")
        page.wait_for_selector("#view .page", timeout=10000)
        page.wait_for_timeout(250)
        assert page.evaluate("document.documentElement.dataset.layout") == layout
        assert page.evaluate("document.documentElement.dataset.theme") == theme
        over = page.evaluate("(() => { const v = document.getElementById('view') || document.documentElement; return v.scrollWidth - v.clientWidth; })()")
        assert over <= 12, f"{layout}/{theme}/{route}: {over}px of sideways scroll"
    ctx.close()
    assert problems == [], problems
