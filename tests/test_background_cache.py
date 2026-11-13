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


def shown(page):
    return page.evaluate("document.documentElement.style.getPropertyValue('--bg-image')")


def test_a_picture_seen_before_swaps_in_one_step(page):
    seen = {}
    for name in (PNG, PNG2):
        page.evaluate("(n) => window.__vxTheme.apply({ theme: 'dark', bg_blur: 12, bg_image: n })", name)
        page.wait_for_function("(n) => document.documentElement.dataset.bg === 'on' && document.documentElement.style.getPropertyValue('--bg-image') !== n", arg=f'url("{seen.get("last", "")}")', timeout=5000)
        seen[name] = shown(page)
        seen["last"] = seen[name]
    same_tick = page.evaluate("""(n) => { window.__vxTheme.apply({ theme: 'dark', bg_blur: 12, bg_image: n });
      return [document.documentElement.style.getPropertyValue('--bg-image'), document.documentElement.dataset.bg]; }""", PNG)
    assert same_tick == [seen[PNG], "on"]      # the same (baked) picture, set in the same tick: nothing is loaded or drawn again


def test_the_blur_is_baked_into_a_small_picture_that_looks_like_the_css_blur(page):
    page.evaluate("(n) => window.__vxTheme.apply({ theme: 'dark', bg_blur: 12, bg_image: n })", PNG2)
    page.wait_for_function("document.documentElement.dataset.bgBaked === 'on' && document.documentElement.style.getPropertyValue('--bg-image').startsWith('url(\"blob:')", timeout=5000)
    assert shown(page).startswith('url("blob:')
    assert page.evaluate("getComputedStyle(document.body, '::before').filter") == "none"      # no blur left for the compositor to redo
    page.evaluate("(n) => window.__vxTheme.apply({ theme: 'dark', bg_blur: 0, bg_image: n })", PNG2)
    page.wait_for_function("document.documentElement.dataset.bgBaked === 'off'", timeout=5000)      # no blur: the picture as it is


def test_a_picture_can_be_warmed_before_it_is_shown(page):
    page.evaluate("(n) => window.__vxTheme.apply({ theme: 'dark', bg_blur: 12, bg_image: n })", PNG)
    page.wait_for_function("document.documentElement.dataset.bgBaked === 'on'", timeout=5000)
    page.evaluate("(n) => window.__vxTheme.warm(n)", PNG2)
    page.wait_for_timeout(400)
    again = page.evaluate("""(n) => { window.__vxTheme.apply({ theme: 'dark', bg_blur: 12, bg_image: n });
      return document.documentElement.style.getPropertyValue('--bg-image').startsWith('url("blob:') && document.documentElement.dataset.bgBaked; }""", PNG2)
    assert again == "on"      # shown in the same tick: it was decoded and blurred while it waited


def test_the_old_picture_fades_out_over_the_new_one_and_leaves(page):
    page.evaluate("(n) => window.__vxTheme.apply({ theme: 'dark', bg_image: n })", PNG2)
    page.wait_for_function("document.documentElement.dataset.bg === 'on'")
    page.evaluate("document.documentElement.dataset.motion = 'full'")
    page.evaluate("(n) => window.__vxTheme.apply({ theme: 'dark', bg_image: n })", PNG)
    assert page.locator(".bg-ghost").count() == 1
    page.wait_for_function("document.querySelectorAll('.bg-ghost').length === 0", timeout=3000)


def test_an_instance_look_swap_changes_the_colours_at_once_and_only_the_picture_fades(page):
    page.evaluate("document.documentElement.dataset.motion = 'full'")
    fading = page.evaluate("""async () => { const { crossfade } = await import('./js/theme.js'); let at = null;
      crossfade(() => { at = document.documentElement.dataset.fading ?? null; document.documentElement.dataset.theme = 'light'; }, { page: false });
      return [at, document.documentElement.dataset.fading ?? null, document.documentElement.dataset.theme]; }""")
    assert fading == [None, None, "light"]      # no page-wide fade (no snapshot of the whole window), the change is in place
    page.evaluate("document.documentElement.dataset.theme = 'dark'")
