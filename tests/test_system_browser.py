"""P8 in headless Chromium (mock backend): Settings subpages and search, Accounts states and the mock toggle, Horizon gate, Trash, import track."""
from pathlib import Path

import pytest

from vortexmc.core.uiserver import UIServer

playwright = pytest.importorskip("playwright.sync_api")
UI = Path(__file__).resolve().parent.parent / "vortexmc" / "ui"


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
    server = UIServer(UI)
    url = server.start()
    yield url
    server.stop()


def open_page(browser, base, route, query="seed=1", width=1100):
    pg = browser.new_page(viewport={"width": width, "height": 800})
    pg.problems = []
    pg.on("console", lambda m: pg.problems.append(m.text) if m.type == "error" else None)
    pg.on("pageerror", lambda e: pg.problems.append(str(e)))
    pg.goto(f"{base}/?mock=1&{query}#{route}")
    pg.wait_for_function("document.querySelector('.page')?.children.length > 0 && !document.querySelector('.page .sk-card')")
    return pg


def fits(pg):
    return pg.evaluate("document.documentElement.scrollWidth <= innerWidth && document.getElementById('view').scrollWidth <= document.getElementById('view').clientWidth")


@pytest.mark.parametrize("width", [900, 1100, 1400])
def test_settings_walks_every_subpage_without_overflow(browser, base, width):
    pg = open_page(browser, base, "/settings", width=width)
    ids = pg.evaluate("[...document.querySelectorAll('.set-nav-item')].map((b) => b.dataset.section)")
    assert ids == ["appearance", "layout", "home", "motion", "launcher", "java", "downloads", "storage", "security", "updates", "about"]
    for section in ids:
        pg.click(f".set-nav-item[data-section={section}]")
        pg.wait_for_selector(f".set-view[data-section={section}]:not([hidden])")
        assert pg.get_attribute(f".set-nav-item[data-section={section}]", "aria-current") == "page"
        assert pg.evaluate("location.hash") == f"#/settings?section={section}"
        assert fits(pg), section
    assert not pg.problems, pg.problems
    pg.close()


def test_old_focus_links_land_on_the_subpage_that_holds_the_card(browser, base):
    pg = open_page(browser, base, "/settings?focus=updates")
    pg.wait_for_selector(".set-view[data-section=updates]:not([hidden]) #updates")
    pg.close()


def test_search_finds_a_row_on_another_subpage_and_lands_on_it(browser, base):
    pg = open_page(browser, base, "/settings")
    pg.get_by_placeholder("Search settings").fill("parallel")
    pg.wait_for_selector(".set-hit")
    pg.locator(".set-hit", has_text="Parallel downloads").click()
    pg.wait_for_selector(".set-view[data-section=downloads]:not([hidden])")
    assert pg.get_by_placeholder("Search settings").input_value() == ""
    pg.get_by_placeholder("Search settings").fill("zzzz")
    pg.wait_for_selector("text=Nothing in Settings matches")
    pg.close()


def test_flag_off_is_calm_and_offline_profiles_still_work(browser, base):
    pg = open_page(browser, base, "/accounts")
    assert "coming in a later update" in pg.inner_text("#ms-later")
    assert pg.get_by_role("button", name="Sign in with Microsoft").count() == 0
    pg.get_by_placeholder("Player name").fill("Marrow")
    pg.get_by_role("button", name="Add profile").click()
    pg.wait_for_selector(".account-row:has-text('Marrow')")
    pg.locator(".account-row").get_by_role("button", name="Use").click()
    pg.wait_for_selector(".acct-name:has-text('Marrow')")
    assert not pg.problems, pg.problems
    pg.close()


def test_mock_toggle_reaches_each_flag_state_without_a_reload(browser, base):
    pg = open_page(browser, base, "/accounts")
    pg.wait_for_selector(".acct-dev")
    pg.get_by_text("Not configured", exact=True).click()
    pg.wait_for_selector("text=Microsoft sign-in is not configured")
    pg.locator(".acct-dev").get_by_text("On", exact=True).click()
    pg.get_by_role("button", name="Sign in with Microsoft").wait_for()
    assert pg.evaluate("window.__vxMockDev.apply({ accounts: 'expired' }) ?? 1")
    pg.get_by_role("button", name="Sign in again").first.wait_for()
    pg.wait_for_selector("text=This sign-in expired")
    assert not pg.problems, pg.problems
    pg.close()


def test_code_view_has_steps_a_copy_button_and_a_countdown(browser, base):
    pg = open_page(browser, base, "/accounts", "msa&seed=1&login=hold")
    pg.get_by_role("button", name="Sign in with Microsoft").click()
    pg.wait_for_selector(".login-code")
    assert pg.locator(".login-steps li").count() == 3
    assert "14:" in pg.inner_text(".login-timer") or "15:" in pg.inner_text(".login-timer")
    assert pg.get_by_role("button", name="Copy code").is_visible()
    assert fits(pg)
    pg.close()


def test_the_signing_state_shows_after_the_code_is_accepted(browser, base):
    pg = open_page(browser, base, "/accounts", "msa&seed=1")
    pg.get_by_role("button", name="Sign in with Microsoft").click()
    pg.wait_for_selector(".login-code")
    pg.wait_for_selector(".login-spin")
    pg.wait_for_selector(".login-done")
    pg.wait_for_selector(".toast")
    pg.close()


@pytest.mark.parametrize("seed, gate", [("none", "signed_out"), ("no_license", "no_license"), ("expired", "expired")])
def test_horizon_gate_says_what_is_actually_wrong(browser, base, seed, gate):
    pg = open_page(browser, base, "/horizon", "msa")
    pg.evaluate(f"window.__vxMockDev.apply({{ accounts: '{seed}' }})")
    pg.wait_for_selector(f".hz-gate[data-gate={gate}]")
    assert pg.get_by_role("button", name="Install Horizon").is_disabled()
    assert not pg.problems, pg.problems
    pg.close()


def test_trash_filters_by_kind_and_text(browser, base):
    pg = open_page(browser, base, "/trash")
    pg.wait_for_selector(".trash-row")
    total = pg.locator(".trash-row").count()
    pg.locator(".trash-chips .chip", has_text="World").click()
    pg.wait_for_function("document.querySelectorAll('.trash-row').length === 1")
    pg.locator(".trash-chips .chip", has_text="Everything").click()
    pg.get_by_placeholder("Search the trash").fill("lithium")
    pg.wait_for_function("document.querySelectorAll('.trash-row').length === 1")
    pg.get_by_placeholder("Search the trash").fill("")
    pg.wait_for_function(f"document.querySelectorAll('.trash-row').length === {total}")
    assert not pg.problems, pg.problems
    pg.close()


def test_security_verdict_and_audit_filter(browser, base):
    pg = open_page(browser, base, "/security")
    pg.wait_for_selector(".sec-verdict[data-worst]")
    pg.wait_for_selector(".audit-list li, .audit-tools, .empty")
    assert fits(pg)
    assert not pg.problems, pg.problems
    pg.close()


def test_import_wizard_shows_where_it_stands(browser, base):
    pg = open_page(browser, base, "/instances")
    pg.evaluate("() => { import('./js/pages/instances/importwizard.js').then((m) => m.importWizard()); }")
    pg.wait_for_selector(".import-track .is-now")
    assert pg.get_attribute(".import-track li:first-child", "aria-current") == "step"
    pg.locator(".import-row:not(:disabled)").first.click()
    pg.wait_for_selector(".import-track li:nth-child(2).is-now")
    assert pg.locator(".import-track .is-done").count() == 1
    pg.close()
