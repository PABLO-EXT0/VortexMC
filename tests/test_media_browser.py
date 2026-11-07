"""M11 UI in headless Chromium (mock backend): worlds + backups, screenshot viewer, server list. Skipped without Chromium."""
import pytest

from vortexmc.core.paths import ui_dir

playwright = pytest.importorskip("playwright.sync_api")
MAKE = "window.pywebview.api.create_instance({ name: 'Survival', mc_version: '1.21', memory_mb: 4096, loader: '', loader_version: '' }).then(r => r.data.id)"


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
    pg = browser.new_page(bypass_csp=True, viewport={"width": 1100, "height": 900})
    pg.problems = []
    pg.on("console", lambda m: pg.problems.append(m.text) if m.type == "error" else None)
    pg.on("pageerror", lambda e: pg.problems.append(str(e)))
    pg.goto(f"{base}/?mock=1#/instances")
    pg.wait_for_function("() => window.pywebview")
    pg.wait_for_selector(".page")
    pg.iid = pg.evaluate(MAKE)
    pg.evaluate(f"location.hash = '#/instance?id={pg.iid}&tab=worlds'")
    pg.wait_for_selector(".worlds-card")
    yield pg
    assert pg.problems == []
    pg.close()


TAB_OF = {".worlds-card": "Worlds", ".servers-card": "Worlds", ".shots-card": "Screenshots"}


def show(page, selector):
    page.get_by_role("tab", name=TAB_OF[selector]).click()
    page.locator(selector).scroll_into_view_if_needed()
    return page.locator(selector)


def test_worlds_list_and_backup_then_restore(page):
    card = show(page, ".worlds-card")
    page.wait_for_selector(".world-row")
    assert card.locator(".world-row").count() == 4
    assert "Hardcore" in card.inner_text() and "Cannot read level.dat" in card.inner_text()
    card.locator(".world-row").first.get_by_role("button", name="Back up").click()
    page.wait_for_selector(".worlds-card .list-row:has-text('Restore')", timeout=6000)
    assert "No backups yet" not in card.inner_text()
    card.get_by_role("button", name="Restore").first.click()
    page.wait_for_function("document.querySelectorAll('.worlds-card .world-row').length === 5", timeout=6000)
    assert "(restored)" in card.inner_text()


def test_delete_a_backup_asks_first(page):
    card = show(page, ".worlds-card")
    page.wait_for_selector(".world-row")
    card.get_by_role("button", name="Back up instance").click()
    page.wait_for_selector(".worlds-card .list-row:has-text('Restore')", timeout=6000)
    card.get_by_label("Delete backup").first.click()
    page.get_by_role("button", name="Cancel").click()
    assert card.get_by_role("button", name="Restore").count() == 1
    card.get_by_label("Delete backup").first.click()
    page.locator("dialog .btn-danger").click()
    page.wait_for_selector(".worlds-card :text('No backups yet')")


def test_screenshots_page_in_and_viewer_keys(page):
    card = show(page, ".shots-card")
    page.wait_for_selector(".shot")
    assert "30 screenshots" in card.inner_text()
    card.locator(".shot").nth(1).click()
    dlg = page.locator("dialog.lightbox")
    dlg.wait_for()
    assert "2 of 30" in dlg.inner_text()
    page.keyboard.press("ArrowRight")
    assert "3 of 30" in dlg.inner_text()
    page.keyboard.press("ArrowLeft")
    page.keyboard.press("ArrowLeft")
    assert "1 of 30" in dlg.inner_text() and dlg.get_by_label("Previous screenshot").is_disabled()
    dlg.get_by_label("Delete screenshot").click()
    assert page.locator("dialog:not(.lightbox)").count() == 0   # no "Are you sure?": it goes to the trash with an Undo toast
    page.wait_for_function("document.querySelector('.lightbox .lightbox-count').textContent === '1 of 29'")
    page.wait_for_selector(".toast:has-text('Deleted') >> text=Undo")
    page.keyboard.press("Escape")
    page.wait_for_function("!document.querySelector('dialog.lightbox')")
    assert "29 screenshots" in card.inner_text()


def test_servers_are_checked_only_on_request_and_validated(page):
    card = show(page, ".servers-card")
    page.wait_for_selector(".srv-row")
    assert card.locator(".srv-row").count() == 3 and "Not checked" in card.inner_text()
    card.get_by_role("button", name="Check status").click()
    page.wait_for_selector(".servers-card .badge:has-text('Online')", timeout=6000)
    assert "Offline" in card.inner_text() and "7 of 40 players" in card.inner_text()
    card.get_by_role("button", name="Add server").click()
    page.locator("#srv-name").fill("New one")
    page.locator("#srv-address").fill("bad address/x")
    page.get_by_role("button", name="Add server").last.click()
    page.wait_for_selector(".field-error")
    page.locator("#srv-address").fill("good.example.com")
    page.get_by_role("button", name="Add server").last.click()
    page.wait_for_function("document.querySelectorAll('.servers-card .srv-row').length === 4")
    assert "Not checked" in card.inner_text()   # a changed list starts unchecked


@pytest.mark.parametrize("width", [900, 1100, 1400])
def test_cards_fit_at_every_width(page, width):
    page.set_viewport_size({"width": width, "height": 900})
    for sel in (".worlds-card", ".shots-card", ".servers-card"):
        show(page, sel)
        page.wait_for_timeout(300)
        assert page.evaluate(f"(() => {{ const c = document.querySelector('{sel}'); return c.scrollWidth - c.clientWidth; }})()") <= 0, sel


def test_horizon_instances_have_worlds_but_no_servers_card(page):
    page.evaluate("window.pywebview.api.create_instance({ name: 'H', mc_version: '26.3', type: 'horizon' }).then(r => { location.hash = '#/instance?id=' + r.data.id; })")
    page.wait_for_function(f"!location.hash.includes('{page.iid}')")
    page.wait_for_selector(".inst-plate")
    page.wait_for_timeout(500)
    assert page.get_by_role("tab", name="Worlds").count() == 1      # since P10a Horizon shares the worlds list
    page.get_by_role("tab", name="Worlds").click()
    page.wait_for_selector(".worlds-card")
    assert page.locator(".servers-card").count() == 0
