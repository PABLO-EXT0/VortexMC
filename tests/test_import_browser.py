"""The import wizard in headless Chromium (mock backend), with the real Content-Security-Policy on."""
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


def open_wizard(browser, base, width=1100, query=""):
    pg = browser.new_page(viewport={"width": width, "height": 900})
    pg.problems = []
    pg.on("console", lambda m: pg.problems.append(m.text) if m.type == "error" else None)
    pg.on("pageerror", lambda e: pg.problems.append(str(e)))
    pg.goto(f"{base}/?mock=1&seed=1&{query}#/instances")
    pg.wait_for_selector(".page")
    pg.get_by_role("button", name="Import", exact=True).click()
    pg.get_by_role("menuitem", name="Import from a launcher").click()
    pg.wait_for_selector(".import-wizard")
    return pg


def shot(pg, name):
    if SHOTS:
        pg.screenshot(path=f"{SHOTS}/{name}.png")


def fits(pg):
    return pg.evaluate("(()=>{const b=document.querySelector('dialog .dialog-body');return b.scrollWidth<=b.clientWidth+1&&document.documentElement.scrollWidth<=document.documentElement.clientWidth+1})()")


@pytest.mark.parametrize("width", [900, 1100, 1400])
def test_the_whole_walk(browser, base, width):
    pg = open_wizard(browser, base, width)
    pg.wait_for_selector(".import-row")
    assert pg.locator(".import-row").count() == 10 and pg.locator(".import-row:disabled").count() == 1
    listed = pg.locator(".import-wizard").inner_text()
    for launcher in ("SKLauncher", "TLauncher", "Crit Launcher", "Lunar Client", "FastClient"):
        assert launcher in listed, launcher
    assert fits(pg)
    shot(pg, f"import-sources-{width}")
    pg.locator(".import-row", has_text="Forge survival").click()
    pg.wait_for_selector(".import-cat")
    assert pg.locator(".import-cat").count() == 7 and not pg.get_by_label("Screenshots").is_checked()
    assert fits(pg)
    shot(pg, f"import-preview-{width}")
    pg.get_by_role("button", name="Continue").click()
    pg.wait_for_selector(".pack-review")
    go = pg.locator(".import-foot .btn-primary")
    assert go.is_disabled()                                       # programs must be confirmed first
    assert pg.get_by_text("api.modrinth.com").count() == 1 and "-javaagent" in pg.inner_text(".pack-review")
    pg.wait_for_timeout(450)
    assert fits(pg)
    shot(pg, f"import-review-{width}")
    pg.get_by_label("I trust this folder", exact=False).check(force=True)
    assert go.is_enabled()
    go.click()
    pg.get_by_text("is ready").wait_for(timeout=8000)
    assert fits(pg)
    shot(pg, f"import-done-{width}")
    assert not pg.problems


@pytest.mark.parametrize("query,text", [("import=empty", "No other launchers found"), ("import=error", "Could not look")])
def test_empty_and_error_states(browser, base, query, text):
    pg = open_wizard(browser, base, query=query)
    pg.get_by_text(text).wait_for()
    shot(pg, f"import-{query[7:]}")
    pg.locator(".import-wizard").count()


def test_blocked_and_full_disk_cannot_continue(browser, base):
    for query in ("import=blocked", "import=full"):
        pg = open_wizard(browser, base, query=query)
        pg.locator(".import-row").first.click()
        pg.wait_for_selector(".import-cat")
        assert pg.get_by_role("button", name="Continue").is_disabled()


def test_a_picked_folder_asks_for_the_version(browser, base):
    pg = open_wizard(browser, base)
    pg.get_by_role("button", name="Choose a folder").click()
    pg.wait_for_selector(".import-cat")
    pg.get_by_role("button", name="Continue").click()
    pg.wait_for_selector(".pack-review")
    assert pg.get_by_label("Minecraft version", exact=False).count() >= 1


def test_first_run_offers_the_import(browser, base):
    pg = browser.new_page(viewport={"width": 1100, "height": 900})
    pg.goto(f"{base}/?mock=1&firstrun=1&step=import")
    pg.wait_for_selector("dialog.wizard[open]")
    pg.get_by_text("Found 9 instances").wait_for()
    pg.locator("dialog.wizard").get_by_role("button", name="Import", exact=True).click()
    pg.wait_for_selector(".import-row")
