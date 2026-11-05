"""The Microsoft sign-in dialog in headless Chromium (mock backend), with the real Content-Security-Policy on."""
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


def accounts(browser, base, query="", width=1100):
    pg = browser.new_page(viewport={"width": width, "height": 800})
    pg.problems = []
    pg.on("console", lambda m: pg.problems.append(m.text) if m.type == "error" else None)
    pg.on("pageerror", lambda e: pg.problems.append(str(e)))
    pg.goto(f"{base}/?mock=1&msa&seed=1&{query}#/accounts")
    pg.wait_for_selector(".page")
    return pg


def shot(pg, name):
    if SHOTS:
        pg.screenshot(path=f"{SHOTS}/{name}.png")


def start(pg):
    pg.get_by_role("button", name="Sign in with Microsoft").click()
    pg.wait_for_selector("dialog[open], .dialog")


@pytest.mark.parametrize("width", [900, 1100, 1400])
def test_code_then_done_then_sign_out(browser, base, width):
    pg = accounts(browser, base, width=width)
    start(pg)
    pg.wait_for_selector(".login-code")
    assert pg.inner_text(".login-code") == "MOCK-CODE"
    shot(pg, f"login-code-{width}")
    pg.wait_for_selector(".toast")
    assert pg.get_by_role("button", name="Sign out").count() == 1
    assert pg.evaluate("document.documentElement.scrollWidth <= innerWidth")
    shot(pg, f"login-done-{width}")
    pg.get_by_role("button", name="Sign out").click()
    pg.locator(".dialog").get_by_role("button", name="Sign out").click()
    pg.get_by_role("button", name="Sign in again").wait_for()
    assert not pg.problems, pg.problems
    pg.close()


@pytest.mark.parametrize("kind, title, retry", [
    ("offline", "You seem to be offline", True), ("denied", "Sign-in was declined", True), ("rate_limited", "Too many attempts", True),
    ("code_expired", "The code expired", True), ("no_license", "No Minecraft licence", False), ("not_approved", "not approved yet", False),
    ("keychain", "keychain is locked", True), ("no_profile", "No Minecraft profile yet", True), ("banned", "banned", False),
])
def test_every_failure_has_its_state(browser, base, kind, title, retry):
    pg = accounts(browser, base, f"login={kind}")
    start(pg)
    pg.wait_for_selector(".banner-danger")
    assert title in pg.inner_text(".banner-danger")
    assert pg.get_by_role("button", name="Try again").is_visible() is retry
    shot(pg, f"login-fail-{kind}")
    assert not pg.problems, pg.problems
    pg.close()


def test_failure_before_a_code_can_be_retried(browser, base):
    pg = accounts(browser, base, "login=early")
    start(pg)
    pg.wait_for_selector(".banner-danger")
    assert "offline" in pg.inner_text(".banner-danger")
    assert pg.get_by_role("button", name="Try again").is_visible()
    pg.close()


def test_memory_only_note(browser, base):
    pg = accounts(browser, base, "tokens=memory")
    pg.get_by_text("until VortexMC closes").wait_for()
    pg.close()


def test_account_without_a_licence_is_told(browser, base):
    pg = accounts(browser, base, "login=nolicence")
    start(pg)
    pg.wait_for_selector(".toast")
    assert "does not own" in pg.inner_text(".toast")
    pg.close()
