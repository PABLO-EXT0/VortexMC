"""A background picture seen before swaps in the same step (preboot.js keeps the last few decoded), so going between Home's wallpaper
and an instance's own one does not wait for a reload and decode each time."""
import pytest

from vortexmc.core.paths import ui_dir
from vortexmc.core.uiserver import UIServer

playwright = pytest.importorskip("playwright.sync_api")


@pytest.fixture(scope="module")
def page():
    server = UIServer(ui_dir())
    base = server.start()
    with playwright.sync_playwright() as p:
        try:
            b = p.chromium.launch()
        except Exception as e:  # noqa: BLE001
            pytest.skip(f"chromium unavailable: {e}")
        pg = b.new_page()
        pg.goto(f"{base}/index.dev.html?mock=1&seed=1")
        pg.wait_for_function("window.__vxTheme !== undefined")
        yield pg
        b.close()

PNG = "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mP8z8BQDwAEhQGAhKmMIQAAAABJRU5ErkJggg=="
PNG2 = "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNkYPhfDwAChwGA60e6kgAAAABJRU5ErkJggg=="


def test_a_picture_seen_before_swaps_in_one_step(page):
    for name in (PNG, PNG2):
        page.evaluate("(n) => window.__vxTheme.apply({ theme: 'dark', bg_image: n })", name)
        page.wait_for_function("(n) => document.documentElement.style.getPropertyValue('--bg-image').includes(n)", arg=name, timeout=5000)
    same_tick = page.evaluate("""(n) => { window.__vxTheme.apply({ theme: 'dark', bg_image: n });
      return document.documentElement.style.getPropertyValue('--bg-image').includes(n) && document.documentElement.dataset.bg; }""", PNG)
    assert same_tick == "on"


def test_the_old_picture_fades_out_over_the_new_one_and_leaves(page):
    page.evaluate("(n) => window.__vxTheme.apply({ theme: 'dark', bg_image: n })", PNG2)
    page.wait_for_function("document.documentElement.dataset.bg === 'on'")
    page.evaluate("document.documentElement.dataset.motion = 'full'")
    page.evaluate("(n) => window.__vxTheme.apply({ theme: 'dark', bg_image: n })", PNG)
    assert page.locator(".bg-ghost").count() == 1
    page.wait_for_function("document.querySelectorAll('.bg-ghost').length === 0", timeout=3000)
