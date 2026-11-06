"""Loads the real UI in headless Chromium (mock backend). Skipped when Playwright or Chromium is missing."""
import pytest

from vortexmc.core.paths import ui_dir
from vortexmc.core.uiserver import UIServer

playwright = pytest.importorskip("playwright.sync_api")

WIDTHS = (900, 1100, 1400)
THEMES = ("dark", "light", "amoled", "glass-dark", "glass-light")
TABS = ("foundations", "controls", "feedback")


@pytest.fixture(scope="module")
def browser():
    with playwright.sync_playwright() as p:
        try:
            b = p.chromium.launch()
        except Exception as e:  # no browser binary installed
            pytest.skip(f"chromium unavailable: {e}")
        yield b
        b.close()


@pytest.fixture(scope="module")
def base():
    server = UIServer(ui_dir())
    url = server.start()
    yield url
    server.stop()


def open_page(browser, base, query, width):
    page = browser.new_page(bypass_csp=True, viewport={"width": width, "height": 900})
    problems = []
    page.on("console", lambda m: problems.append(m.text) if m.type == "error" else None)
    page.on("pageerror", lambda e: problems.append(str(e)))
    page.goto(f"{base}/?mock=1&{query}")
    page.wait_for_selector(".page-head, .page", timeout=5000)
    page.wait_for_timeout(300)
    return page, problems


@pytest.mark.parametrize("width", WIDTHS)
@pytest.mark.parametrize("tab", TABS)
def test_gallery_tabs_render_without_errors_or_sideways_scroll(browser, base, width, tab):
    page, problems = open_page(browser, base, f"#/design?tab={tab}", width)
    page.wait_for_selector(".gx-block")
    assert problems == []
    assert page.evaluate("document.getElementById('view').scrollWidth <= document.getElementById('view').clientWidth")
    page.close()


@pytest.mark.parametrize("theme", THEMES)
def test_every_theme_renders_the_gallery(browser, base, theme):
    page, problems = open_page(browser, base, f"theme={theme}#/design?tab=controls", 1100)
    assert page.evaluate("document.documentElement.dataset.theme") == theme
    assert problems == []
    page.close()


def test_interface_font_loads_and_icons_resolve(browser, base):
    page, problems = open_page(browser, base, "#/design?tab=foundations", 1100)
    page.wait_for_function("document.fonts.check('14px \"Onest Variable\"')")
    assert page.evaluate("getComputedStyle(document.body).fontFamily").startswith('"Onest Variable"')
    page.wait_for_selector(".gx-icon")
    missing = page.evaluate("""async () => {
      const text = await (await fetch('assets/icons.svg')).text();
      const ids = new Set([...text.matchAll(/<symbol id="([^"]+)"/g)].map((m) => m[1]));
      return [...document.querySelectorAll('svg.icon use')].map((u) => u.getAttribute('href').split('#')[1]).filter((id) => !ids.has(id));
    }""")
    assert missing == [] and problems == []
    page.close()


def test_every_other_page_still_renders(browser, base):
    for route in ("/", "/instances", "/horizon", "/discover", "/accounts", "/settings"):
        page, problems = open_page(browser, base, f"#{route}", 1100)
        assert problems == [], route
        assert page.evaluate("document.getElementById('view').scrollWidth <= document.getElementById('view').clientWidth"), route
        page.close()


SHIMMER = "getComputedStyle(document.querySelector('.skeleton'), '::after').animationName"
DUR = "getComputedStyle(document.documentElement).getPropertyValue('--dur-3')"


def test_reduced_motion_setting_stops_looping_animation(browser, base):
    page, _ = open_page(browser, base, "#/design?tab=feedback", 1100)
    page.wait_for_selector(".skeleton")
    assert page.evaluate(SHIMMER) == "shimmer"
    page.evaluate("document.documentElement.dataset.motion = 'reduced'")
    assert page.evaluate(SHIMMER) == "none"
    assert page.evaluate("getComputedStyle(document.querySelector('.btn[aria-busy]'), '::after').animationName") == "none"
    assert page.evaluate("document.documentElement.style.getPropertyValue('--motion-scale')") == ""
    assert page.evaluate("getComputedStyle(document.documentElement).getPropertyValue('--motion-scale').trim()") == "0"
    page.close()


def test_os_reduced_motion_is_honored(browser, base):
    page = browser.new_page(bypass_csp=True, viewport={"width": 1100, "height": 900}, reduced_motion="reduce")
    page.goto(f"{base}/?mock=1#/design?tab=feedback")
    page.wait_for_selector(".skeleton")
    assert page.evaluate(SHIMMER) == "none"
    page.close()
