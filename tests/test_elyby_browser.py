"""The Ely.by sign-in dialog, the account rows and the skin page in headless Chromium (mock backend), real CSP on."""
import os
from pathlib import Path

import pytest

from vortexmc.core.uiserver import UIServer

playwright = pytest.importorskip("playwright.sync_api")
UI = Path(__file__).resolve().parent.parent / "vortexmc" / "ui"
SHOTS = os.environ.get("VORTEX_SHOTS")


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


def accounts(browser, base, width=1100, route="accounts"):
    pg = browser.new_page(viewport={"width": width, "height": 800})
    pg.problems = []
    pg.on("console", lambda m: pg.problems.append(m.text) if m.type == "error" else None)
    pg.on("pageerror", lambda e: pg.problems.append(str(e)))
    pg.goto(f"{base}/?mock=1&seed=1#/{route}")
    pg.wait_for_selector(".page")
    return pg


def fill(pg, user, password):
    dlg = pg.locator("dialog[open]")
    dlg.get_by_label("Username or email").fill(user)
    dlg.get_by_label("Password", exact=True).fill(password)
    dlg.get_by_role("button", name="Sign in", exact=True).click()
    return dlg


def open_dialog(pg):
    pg.get_by_role("button", name="Sign in with Ely.by").click()
    pg.wait_for_selector("dialog[open]")


@pytest.mark.parametrize("width", [900, 1100, 1400])
def test_sign_in_shows_an_ely_by_account_that_can_sign_out(browser, base, width):
    pg = accounts(browser, base, width)
    open_dialog(pg)
    fill(pg, "ElyAlex", "secret")
    pg.wait_for_selector(".toast")
    assert pg.locator(".acct-plate").get_by_text("ElyAlex").count() and pg.locator(".acct-marks").get_by_text("Ely.by").count()
    assert pg.evaluate("document.documentElement.scrollWidth <= innerWidth")
    if SHOTS:
        pg.screenshot(path=f"{SHOTS}/ely-accounts-{width}.png")
    pg.get_by_role("button", name="Sign out").click()
    pg.locator("dialog[open]").get_by_role("button", name="Sign out").click()
    pg.get_by_role("button", name="Sign in again").first.wait_for()
    assert not pg.problems, pg.problems
    pg.close()


def test_wrong_password_is_explained_and_the_field_is_cleared(browser, base):
    pg = accounts(browser, base)
    open_dialog(pg)
    dlg = fill(pg, "ElyAlex", "wrong")
    dlg.get_by_text("did not accept that username or password").wait_for()
    assert dlg.get_by_label("Password", exact=True).input_value() == ""
    assert not pg.problems, pg.problems
    pg.close()


def test_two_factor_asks_for_the_code_then_accepts_it(browser, base):
    pg = accounts(browser, base)
    open_dialog(pg)
    dlg = fill(pg, "ElyAlex2fa", "secret")
    dlg.get_by_label("Two-factor code").wait_for()
    dlg.get_by_label("Password", exact=True).fill("secret")
    dlg.get_by_label("Two-factor code").fill("000000")
    dlg.get_by_role("button", name="Sign in", exact=True).click()
    dlg.get_by_text("code was not accepted").wait_for()
    dlg.get_by_label("Password", exact=True).fill("secret")
    dlg.get_by_label("Two-factor code").fill("123456")
    dlg.get_by_role("button", name="Sign in", exact=True).click()
    pg.wait_for_selector(".toast")
    pg.wait_for_selector("dialog[open]", state="detached")
    assert not pg.problems, pg.problems
    pg.close()


def test_the_skin_page_sends_changes_to_ely_by(browser, base):
    pg = accounts(browser, base)
    open_dialog(pg)
    fill(pg, "ElyAlex", "secret")
    pg.wait_for_selector(".toast")
    pg.get_by_role("link", name="Skin").first.click() if pg.get_by_role("link", name="Skin").count() else pg.get_by_text("Skin", exact=True).first.click()
    pg.get_by_role("button", name="Change on ely.by").wait_for()
    assert pg.get_by_role("button", name="Choose PNG").count() == 0 and pg.get_by_role("button", name="Apply").count() == 0
    assert not pg.problems, pg.problems
    pg.close()
