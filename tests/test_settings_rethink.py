"""Settings after the rework: grouped, searchable, live preview, nothing lost. Headless Chromium, mock backend."""
import pytest

from vortexmc.core.paths import ui_dir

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
    from vortexmc.core.uiserver import UIServer
    server = UIServer(ui_dir())
    url = server.start()
    yield url
    server.stop()


@pytest.fixture
def page(browser, base):
    pg = browser.new_page(viewport={"width": 1100, "height": 800})
    pg.problems = []
    pg.on("console", lambda m: pg.problems.append(m.text) if m.type == "error" else None)
    pg.on("pageerror", lambda e: pg.problems.append(str(e)))
    yield pg
    assert not pg.problems
    pg.close()


def open_settings(page, base, section="appearance"):
    page.goto(f"{base}/?mock=1&seed=1&skin=0&splash=0&motion=reduced#/settings?section={section}")
    page.wait_for_selector(".set-view:not([hidden])")


def test_every_section_is_still_reachable(page, base):
    open_settings(page, base)
    ids = page.evaluate("[...document.querySelectorAll('.set-nav-item')].map((b) => b.dataset.section)")
    assert ids == ["appearance", "layout", "home", "motion", "launcher", "java", "downloads", "storage", "security", "updates", "about"]


def test_reduce_motion_and_transparency_moved_to_motion_and_accessibility(page, base):
    open_settings(page, base, "motion")
    for name in ("motion", "transparency"):
        assert page.locator(f".set-view:not([hidden]) [data-key={name}]").count() == 1
    open_settings(page, base, "layout")
    assert page.locator(".set-view:not([hidden]) [data-key=motion]").count() == 0


def test_slash_focuses_search_and_finds_rows_in_other_sections(page, base):
    open_settings(page, base)
    page.keyboard.press("/")
    assert page.evaluate("document.activeElement?.dataset.key ?? document.activeElement?.name") == "set-search"
    page.keyboard.type("reduce motion")
    page.wait_for_selector(".set-hit")
    assert "Motion and accessibility" in page.inner_text(".set-hit")
    assert page.locator(".set-hit mark").count() == 1
    page.click(".set-hit")
    page.wait_for_selector(".set-view[data-section=motion]:not([hidden])")


def test_pointing_at_a_theme_previews_it_and_leaving_restores(page, base):
    open_settings(page, base)
    before = page.evaluate("document.documentElement.dataset.theme")
    card = page.locator(".theme-card[aria-pressed=false]").first
    card.scroll_into_view_if_needed()
    card.hover()
    page.wait_for_function(f"document.documentElement.dataset.theme !== '{before}'")
    page.mouse.move(5, 5)
    page.wait_for_function(f"document.documentElement.dataset.theme === '{before}'")
    assert page.evaluate("window.pywebview.api.get_config().then((c) => c.data.ui.theme)") == before   # nothing was saved


def test_clicking_a_theme_keeps_it_and_the_top_bar_names_it(page, base):
    open_settings(page, base)
    card = page.locator(".theme-card[aria-pressed=false]").first
    name = card.locator(".theme-name").inner_text()
    card.click()
    page.wait_for_selector(f".theme-card[aria-pressed=true] .theme-name:text-is('{name}')")
    assert page.inner_text(".preset-chip-name") == name   # not "Custom look"


def test_setting_rows_keep_the_control_beside_its_label_on_a_wide_window(browser, base):
    pg = browser.new_page(viewport={"width": 1600, "height": 900})
    open_settings(pg, base, "layout")
    gap = pg.evaluate("""(() => { const r = document.querySelector('.set-view:not([hidden]) .setting:has([data-key=nav_compact])');
      const l = r.querySelector('.setting-label').getBoundingClientRect(), c = r.querySelector('.setting-control').getBoundingClientRect();
      return c.left - l.left; })()""")
    assert gap < 520, gap    # was the full row width (700+ px) at 1400
    pg.close()


def test_a_focus_link_scrolls_to_its_card_without_a_fixed_delay(page, base):
    page.goto(f"{base}/?mock=1&seed=1&skin=0&splash=0&motion=reduced#/settings?focus=trash")
    page.wait_for_selector(".set-view[data-section=storage]:not([hidden])")
    page.wait_for_function("document.getElementById('trash') && document.getElementById('trash').getBoundingClientRect().top < 400", timeout=3000)


def test_no_control_was_lost_in_the_rework(page, base):
    """tests/golden/settings_controls.json is every data-key the 11 sections had before the rework (UI_INVENTORY.md > 2)."""
    import json
    from pathlib import Path
    wanted = set(json.loads((Path(__file__).parent / "golden" / "settings_controls.json").read_text(encoding="utf-8")))
    seen = set()
    for section in ("appearance", "layout", "home", "motion", "launcher", "java", "downloads", "storage", "security", "updates", "about"):
        open_settings(page, base, section)
        page.wait_for_timeout(250)
        seen |= set(page.evaluate("[...document.querySelectorAll('.set-view:not([hidden]) [data-key]')].map((e) => e.dataset.key)"))
    assert wanted <= seen, sorted(wanted - seen)
