"""P7 in headless Chromium (mock backend): Discover's filters, target and in-place install, the versions drawer, the Downloads panel."""
import pytest

from vortexmc.core.paths import ui_dir

playwright = pytest.importorskip("playwright.sync_api")
FABRIC = "window.pywebview.api.create_instance({ type: 'vanilla', name: 'Daily', version: '1.21.1', loader: 'fabric' }).then(r => r.data.id)"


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


def open_discover(browser, base, query="", width=1100, theme="dark"):
    page = browser.new_context(viewport={"width": width, "height": 800}, bypass_csp=True).new_page()
    page.errors = []
    page.on("pageerror", lambda e: page.errors.append(str(e)))
    page.goto(f"{base}/?mock=1&theme={theme}{query}")
    page.wait_for_function("window.pywebview && document.querySelector('.nav, nav, aside')")
    page.iid = page.evaluate(FABRIC)
    page.evaluate(f"location.hash = '#/discover?instance={page.iid}'")
    page.wait_for_selector(".content-card")
    return page


@pytest.mark.parametrize("width", [900, 1100, 1400])
@pytest.mark.parametrize("theme", ["dark", "glass-light", "high-contrast"])
def test_no_sideways_scroll(browser, base, width, theme):
    p = open_discover(browser, base, width=width, theme=theme)
    assert p.evaluate("document.querySelector('#view').scrollWidth <= document.querySelector('#view').clientWidth + 12")
    assert p.evaluate("[...document.querySelectorAll('.content-card')].every(c => c.scrollWidth <= c.clientWidth + 1)")
    assert not p.errors


def test_filters_sit_beside_results_when_wide_and_open_on_demand_when_narrow(browser, base):
    wide = open_discover(browser, base, width=1400)
    assert wide.is_visible(".disc-filters") and not wide.is_visible(".disc-filter-toggle")
    narrow = open_discover(browser, base, width=900)
    assert not narrow.is_visible(".disc-filters")
    narrow.click(".disc-filter-toggle")
    assert narrow.is_visible(".disc-filters")


def test_install_happens_in_the_card_without_redrawing_the_list(browser, base):
    p = open_discover(browser, base)
    p.evaluate("window.__first = document.querySelectorAll('.content-card')[0]")
    card = p.locator(".content-card", has_text="Quiet Caves")
    card.get_by_role("button", name="Install Quiet Caves").click()
    card.get_by_text("Installed").wait_for(timeout=8000)
    assert p.evaluate("window.__first === document.querySelectorAll('.content-card')[0]")
    assert not p.errors


def test_browse_only_install_asks_for_a_target(browser, base):
    p = open_discover(browser, base)
    p.click("button.disc-target")
    p.get_by_role("menuitemradio", name="No instance").click()
    p.wait_for_function("document.querySelector('.disc-target-name').textContent === 'Choose an instance'")
    p.locator(".content-card .content-install").first.click()
    p.wait_for_selector("[role=menuitemradio]")


def test_modpack_tab_says_it_makes_its_own_instance(browser, base):
    p = open_discover(browser, base)
    p.get_by_role("tab", name="Modpacks").click()
    p.wait_for_selector("text=Modpacks create a new instance")
    p.wait_for_selector(".content-card")


def test_removable_filter_chip_clears_its_filter(browser, base):
    p = open_discover(browser, base, width=1400)
    p.click(".disc-switch .toggle")
    p.wait_for_selector(".disc-active .chip-removable")
    p.click(".disc-active .chip-removable button")
    p.wait_for_function("document.querySelector('.disc-active').hidden")


def test_versions_drawer_filters_by_channel(browser, base):
    p = open_discover(browser, base)
    p.locator("button.content-title").first.click()
    p.wait_for_selector(".dialog-drawer .version-row")
    assert p.locator(".version-row").count() == 3
    p.get_by_role("button", name="Beta and alpha").click()
    p.wait_for_function("document.querySelectorAll('.version-row').length === 1")


def test_downloads_panel_pill_and_rows(browser, base):
    p = open_discover(browser, base, query="&downloads=stopped")
    assert p.get_attribute("#task-pill > button", "data-mode") == "stopped"
    p.evaluate("window.pywebview.api.start_demo_task(30)")
    p.wait_for_selector("#task-pill > button[data-mode=running]")
    p.click("#task-pill > button")
    p.wait_for_selector(".task-item[data-state=running]")
    assert p.locator(".downloads-stopped .task-item").count() == 3
    p.get_by_role("button", name="Discard").first.click()
    p.wait_for_function("document.querySelectorAll('.downloads-stopped .task-item').length === 2")


def test_message_keeps_step_and_rate_apart(browser, base):
    p = open_discover(browser, base)
    out = p.evaluate("import('./js/components/task_row.js').then(m => [m.splitMessage('Libraries: 3/40 files · 1.2 MB/s · 12s left'), m.splitMessage('Verifying · 3 of 9')])")
    assert out == [{"step": "Libraries: 3/40 files", "rate": "1.2 MB/s · 12s left"}, {"step": "Verifying · 3 of 9", "rate": ""}]


def test_glyph_is_stable_and_differs():
    import shutil
    import subprocess
    if not shutil.which("node"):
        pytest.skip("node missing")
    code = "import('%s').then(({ glyphCells: g }) => { const a = JSON.stringify(g('one')); console.log(a === JSON.stringify(g('one')), a !== JSON.stringify(g('two')), g('x').length >= 5); })" % (ui_dir() / "js/components/glyph.js").as_uri()
    assert subprocess.run(["node", "-e", code], capture_output=True, text=True).stdout.split() == ["true", "true", "true"]
