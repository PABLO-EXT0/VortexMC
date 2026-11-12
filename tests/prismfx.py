"""Shared by the Prism Layout browser tests: the browser and server fixtures, open_page and small probes."""
import pytest

from vortexmc.core.paths import ui_dir
from vortexmc.core.uiserver import UIServer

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
    server = UIServer(ui_dir())
    url = server.start()
    yield url
    server.stop()


def open_page(browser, base, route="", query="layout=prismlayout", width=1280, height=820):
    page = browser.new_context(viewport={"width": width, "height": height}).new_page()
    problems = []
    page.on("console", lambda m: problems.append(m.text) if m.type == "error" else None)
    page.on("pageerror", lambda e: problems.append(str(e)))
    page.goto(f"{base}/?mock=1&seed=1&servers=seed&skin=0&{query}{route}")
    page.wait_for_selector(".page", timeout=10000)
    page.wait_for_timeout(900)
    return page, problems


VISIBLE = "(sel) => { const e = document.querySelector(sel); return !!e && getComputedStyle(e).display !== 'none' && e.offsetWidth > 0; }"


def saved(page):
    """ui.prismlayout as the backend has it."""
    page.wait_for_timeout(400)     # theme.js saves 200 ms after the last change
    return page.evaluate("import('./js/api.js').then((m) => m.api.get_config()).then((c) => c.ui.prismlayout)")
