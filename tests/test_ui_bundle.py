"""The shipped page (index.html + dist/) matches the sources and boots: every page renders from the bundle with no errors."""
import subprocess
import sys
from pathlib import Path

import pytest

from vortexmc.core.paths import ui_dir

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT / "tools"))
import build_ui  # noqa: E402

ROUTES = ["#/", "#/instances", "#/horizon", "#/discover", "#/accounts", "#/settings", "#/security", "#/trash", "#/themelab"]


def test_bundle_is_built_from_the_current_sources():
    stamp = (build_ui.DIST / "STAMP").read_text(encoding="utf-8").strip()
    assert stamp == build_ui.stamp(), "UI sources changed: run python tools/build_ui.py and commit vortexmc/ui/dist and index.html"


def test_index_html_loads_only_the_bundle():
    html = (build_ui.UI / "index.html").read_text(encoding="utf-8")
    assert html.count('rel="stylesheet"') == 1 and 'src="dist/app.mjs"' in html and "js/app.js" not in html


def test_pages_split_into_lazy_chunks():
    entry = (build_ui.DIST / "app.mjs").stat().st_size
    assert entry < 60_000, "the entry module should hold the shell only; pages load on entry"
    assert len(list((build_ui.DIST / "chunks").glob("*.mjs"))) > 20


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


@pytest.mark.parametrize("route", ROUTES)
def test_every_page_renders_from_the_bundle(browser, base, route):
    page = browser.new_page(viewport={"width": 1100, "height": 800})
    problems, urls = [], []
    page.on("console", lambda m: problems.append(m.text) if m.type == "error" else None)
    page.on("pageerror", lambda e: problems.append(str(e)))
    page.on("request", lambda r: urls.append(r.url))
    page.goto(f"{base}/?mock=1&seed=1&skin=0{route}")
    page.wait_for_selector("#view .page", timeout=15000)
    page.wait_for_timeout(300)
    assert not problems
    stray = [u for u in urls if "/js/" in u and not u.endswith(("/js/preboot.js", "/js/color_core.js")) and "/js/i18n/" not in u]
    assert not stray, stray
    assert page.evaluate("document.querySelectorAll('link[rel=stylesheet]').length") == 1
    page.close()
