"""M17 UI in mock mode, with the real Content-Security-Policy ON (no bypass): any inline script, eval or blocked load
shows up as a console error and fails these tests."""
import os
from pathlib import Path

import pytest

from vortexmc.core.uiserver import UIServer

playwright = pytest.importorskip("playwright.sync_api")
expect = playwright.expect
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


def open_page(browser, base, hash_="", width=1100, query=""):
    pg = browser.new_page(viewport={"width": width, "height": 900})
    pg.problems = []
    pg.on("console", lambda m: pg.problems.append(m.text) if m.type == "error" else None)
    pg.on("pageerror", lambda e: pg.problems.append(str(e)))
    pg.goto(f"{base}/?mock=1&{query}#{hash_}")
    pg.wait_for_selector(".page", timeout=8000)
    pg.wait_for_timeout(500)
    return pg


def shot(pg, name):
    if SHOTS:
        pg.screenshot(path=f"{SHOTS}/{name}.png", full_page=True)


def no_overflow(pg):
    return pg.evaluate("document.documentElement.scrollWidth <= document.documentElement.clientWidth + 1")


@pytest.mark.parametrize("width", [900, 1100, 1400])
def test_security_page_renders_without_csp_errors_or_overflow(browser, base, width):
    pg = open_page(browser, base, "/security", width)
    pg.wait_for_selector(".sec-item")
    assert pg.locator(".sec-item").count() == 7 and "telemetry" in pg.inner_text(".sec-privacy")
    assert no_overflow(pg) and not pg.problems
    shot(pg, f"security-{width}")
    pg.close()


def test_diagnostics_preview_lists_files_and_saves(browser, base):
    pg = open_page(browser, base, "/security")
    pg.get_by_role("button", name="Export diagnostics").click()
    pg.wait_for_selector("dialog[open] .sec-preview")
    text = pg.inner_text("dialog[open]")
    assert "launcher.log" in text and "hidden" in text
    shot(pg, "diagnostics")
    pg.get_by_role("button", name="Save the zip").click()
    pg.wait_for_selector(".toast")
    assert "vortexmc-diagnostics" in pg.inner_text(".toast") and not pg.problems
    pg.close()


def test_clear_caches_and_audit_log_ask_first(browser, base):
    pg = open_page(browser, base, "/security")
    pg.get_by_role("button", name="Clear caches").click()
    pg.wait_for_selector("dialog[open]")
    pg.get_by_role("button", name="Clear caches").last.click()
    pg.wait_for_selector(".toast")
    pg.get_by_role("button", name="Clear log").click()
    pg.wait_for_selector("dialog[open]")
    pg.get_by_role("button", name="Clear the log").click()
    expect(pg.locator(".audit-list li")).to_have_count(1)
    assert not pg.problems
    pg.close()


def test_risky_jvm_args_ask_and_cancel_restores_the_field(browser, base):
    pg = open_page(browser, base, "/instances")
    iid = pg.evaluate("window.pywebview.api.create_instance({ name: 'Survival', mc_version: '1.21', memory_mb: 4096, loader: '', loader_version: '' }).then(r => r.data.id)")
    pg.evaluate(f"location.hash = '#/instance?id={iid}&tab=settings'")
    pg.wait_for_selector("input[aria-label='JVM arguments']", timeout=8000)
    field = pg.locator("input[aria-label='JVM arguments']")
    field.fill("-javaagent:x.jar")
    field.press("Tab")
    pg.wait_for_selector("dialog[open]")
    assert "run code" in pg.inner_text("dialog[open]")
    shot(pg, "risk-dialog")
    pg.get_by_role("button", name="Cancel").click()
    expect(field).to_have_value("")
    assert not pg.problems
    pg.close()


def test_import_review_requires_every_confirmation(browser, base):
    pg = open_page(browser, base, "/instances")
    pg.get_by_role("button", name="Import", exact=True).click()
    pg.get_by_role("menuitem", name="Import instance zip").click()
    pg.wait_for_selector("dialog[open] .pack-review")
    go = pg.locator("dialog[open]").get_by_role("button", name="Import", exact=True)
    assert go.is_disabled()                                     # programs not confirmed yet
    text = pg.inner_text("dialog[open]")
    assert "setup.bat" in text and "-javaagent" in text and "Nothing: everything is inside the file" in text
    shot(pg, "import-review")
    pg.locator("label.check", has_text="I trust this zip").click()
    assert go.is_enabled() and not pg.problems
    pg.close()
