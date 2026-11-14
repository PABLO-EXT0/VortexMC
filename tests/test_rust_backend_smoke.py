"""The real UI (no ?mock=1) boots against the Rust backend: first page, onboarding, app_info and get_config round trips.
Runs only with VX_BACKEND=rust (it needs the binary: cargo build -p vx-shell --bin vortexmc)."""
import os

import pytest

pytestmark = pytest.mark.skipif(os.environ.get("VX_BACKEND") != "rust", reason="needs the Rust backend (VX_BACKEND=rust)")
playwright = pytest.importorskip("playwright.sync_api")


@pytest.fixture(scope="module")
def rust():
    from rustbackend import RustUIServer
    server = RustUIServer()
    yield server.start()
    server.stop()


@pytest.fixture(scope="module")
def browser():
    with playwright.sync_playwright() as p:
        try:
            b = p.chromium.launch()
        except Exception as e:
            pytest.skip(f"chromium unavailable: {e}")
        yield b
        b.close()


def test_the_ui_boots_on_the_rust_backend_and_the_bridge_round_trips(browser, rust):
    page = browser.new_page(bypass_csp=True, viewport={"width": 1100, "height": 820})
    problems = []
    page.on("console", lambda m: problems.append(m.text) if m.type == "error" else None)
    page.on("pageerror", lambda e: problems.append(str(e)))
    page.goto(f"{rust}/index.dev.html?splash=0")
    page.wait_for_selector(".page, dialog[open]", timeout=15000)
    page.wait_for_timeout(500)
    assert not problems, problems
    info = page.evaluate("window.pywebview.api.app_info()")
    assert info["ok"] and info["data"]["name"] == "VortexMC" and info["data"]["version"]
    ob = page.evaluate("window.pywebview.api.get_onboarding()")
    assert ob["ok"] and ob["data"]["steps"][0] == "welcome"
    cfg = page.evaluate("window.pywebview.api.set_config({ui: {radius: 5}})")
    assert cfg["ok"] and cfg["data"]["ui"]["radius"] == 5
    assert page.evaluate("window.pywebview.api.get_config()")["data"]["ui"]["radius"] == 5
    assert page.evaluate("window.pywebview.api.report_startup({first_paint: 12.5, kind: 'cold'})")["data"]["first_paint"] == 12.5
    page.close()
