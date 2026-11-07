"""M19a UI in headless Chromium (mock backend): Horizon screenshots tab, Mods sections, sets, updates, registry browser, hostile text."""
import pytest

from vortexmc.core.paths import ui_dir

playwright = pytest.importorskip("playwright.sync_api")
MAKE = "window.pywebview.api.create_instance({ type: 'horizon', name: 'Hz', channel: 'native' }).then(r => r.data.id)"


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


def open_page(browser, base, query="", width=1100):
    ctx = browser.new_context(viewport={"width": width, "height": 800}, bypass_csp=True)
    page = ctx.new_page()
    errors = []
    page.on("pageerror", lambda e: errors.append(str(e)))
    page.goto(f"{base}/?mock=1{query}")
    page.wait_for_function("window.pywebview && document.querySelector('.nav, nav, aside')")
    page.errors = errors
    return page, page.evaluate(MAKE)


@pytest.fixture
def page(browser, base):
    p, iid = open_page(browser, base)
    p.iid = iid
    yield p
    assert p.errors == []
    p.context.close()


def go(page, route):
    page.evaluate("r => { location.hash = r; }", route)


def test_screenshots_tab_groups_filters_and_views(page):
    go(page, f"#/instance?id={page.iid}&tab=screenshots")
    page.wait_for_selector(".shot-day")
    assert page.locator(".shot-tile").count() < 30 or page.locator(".shot-day").count() > 1
    page.get_by_placeholder("Search by file name").fill("nothing-at-all")
    page.wait_for_selector("text=Nothing matches")
    page.get_by_placeholder("Search by file name").fill("")
    page.wait_for_selector(".shot")
    page.locator(".shot").first.click()
    box = page.locator("dialog.lightbox")
    box.wait_for()
    assert "1 of 30" in box.inner_text()
    page.keyboard.press("+")
    page.wait_for_selector(".lightbox-frame.is-zoomed")
    page.keyboard.press("0")
    page.wait_for_selector(".lightbox-frame:not(.is-zoomed)")
    box.get_by_label("Use as background").wait_for()
    box.get_by_label("Save as").wait_for()
    page.keyboard.press("End")
    assert "30 of 30" in box.inner_text()
    page.keyboard.press("Escape")


def test_new_screenshot_appears_while_the_tab_is_open(page):
    go(page, f"#/instance?id={page.iid}&tab=screenshots")
    page.wait_for_selector("text=30 screenshots.")
    page.evaluate("id => window.__mockAddShot(id)", page.iid)
    page.wait_for_selector("text=31 screenshots.", timeout=5000)


def test_bulk_select_delete_and_undo(page):
    go(page, f"#/instance?id={page.iid}&tab=screenshots")
    page.wait_for_selector(".shot-check")
    page.locator(".shot-tile").first.hover()
    page.locator(".shot-check .check").first.click()
    page.wait_for_selector("text=1 selected")
    page.locator(".shot-select").get_by_role("button", name="Delete").click()
    page.wait_for_selector("text=29 screenshots.")
    page.wait_for_selector(".toast >> text=Undo")


def test_empty_state_says_how(browser, base):
    p, iid = open_page(browser, base, "&shots=empty")
    go(p, f"#/instance?id={iid}&tab=screenshots")
    p.wait_for_selector("text=Press F2 in the game")
    p.context.close()


def test_mods_tab_sections_sets_and_updates(page):
    go(page, f"#/instance?id={page.iid}&tab=mods")
    page.wait_for_selector(".native-section")
    titles = page.locator(".native-section").all_inner_texts()
    assert len(titles) == 3
    assert page.get_by_text("Update to 0.4.0").count() >= 1
    page.get_by_role("button", name="See what changed").click()
    page.wait_for_selector("dialog >> text=New lamps")
    page.get_by_role("button", name="Update 1 mod").click()
    page.wait_for_selector(".toast >> text=Updated 1 mod")
    page.get_by_role("button", name="Use").first.click()
    page.wait_for_selector(".toast:has-text('Switched to Vanilla Horizon')")


def test_a_dropped_jar_is_explained(page):
    go(page, f"#/instance?id={page.iid}&tab=mods")
    page.wait_for_selector(".native-mods")
    page.evaluate("""() => {
      const dt = new DataTransfer();
      dt.items.add(new File(['x'], 'sodium.jar'));
      document.querySelector('.native-mods').dispatchEvent(new DragEvent('drop', { dataTransfer: dt, bubbles: true, cancelable: true }));
    }""")
    page.wait_for_selector(".toast >> text=do not run on Horizon")


def test_registry_filters_detail_and_prepare_note(page):
    go(page, f"#/discover?instance={page.iid}")
    page.wait_for_selector(".content-card")
    page.get_by_role("link", name="Details").first.click()
    page.wait_for_selector("text=What this can do")
    page.wait_for_selector(".md strong")
    assert page.locator(".md a").count() == 1          # the javascript: link stayed plain text
    page.get_by_role("link", name="Back to the registry").click()
    page.wait_for_selector(".content-card")


def test_hostile_registry_text_stays_text(browser, base):
    p, iid = open_page(browser, base, "&registry=hostile")
    go(p, f"#/discover?instance={iid}")
    p.wait_for_selector("text=<img src=x onerror=alert(1)>")
    assert p.locator(".content-card img[src='x'], .content-card script").count() == 0
    assert p.errors == []
    p.context.close()


def test_registry_down_has_a_retry(browser, base):
    p, iid = open_page(browser, base, "&registry=down")
    go(p, f"#/discover?instance={iid}")
    p.wait_for_selector("text=could not be reached")
    p.get_by_role("button", name="Try again").wait_for()
    p.context.close()


@pytest.mark.parametrize("width", [900, 1100, 1400])
def test_no_sideways_scroll(browser, base, width):
    p, iid = open_page(browser, base, width=width)
    for route, mark in ((f"#/instance?id={iid}&tab=screenshots", ".shot"), (f"#/instance?id={iid}&tab=mods", ".native-section"), (f"#/discover?instance={iid}", ".content-card")):
        go(p, route)
        p.wait_for_selector(mark)
        over = p.evaluate("() => { const m = document.querySelector('main') ?? document.documentElement; return m.scrollWidth - m.clientWidth; }")
        assert over <= 12, route     # 12 px: the known tooltip overflow from M10
    p.context.close()


def test_use_as_background_makes_a_screenshot_the_app_backdrop(page):
    go(page, f"#/instance?id={page.iid}&tab=screenshots")
    page.wait_for_selector(".shot")
    page.locator(".shot").first.click()
    box = page.locator("dialog.lightbox")
    box.wait_for()
    box.get_by_label("Use as background").click()
    page.wait_for_function("document.documentElement.dataset.bg === 'on'", timeout=8000)
    assert page.evaluate("getComputedStyle(document.body, '::before').backgroundImage").startswith('url("data:image/')
    assert page.errors == []
