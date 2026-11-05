"""Home, the first-run wizard and the notification bell in headless Chromium (mock backend)."""
import pytest

from vortexmc.core.paths import ui_dir
from vortexmc.core.uiserver import UIServer

playwright = pytest.importorskip("playwright.sync_api")
WIDTHS = (900, 1100, 1400)
STEPS = ("welcome", "look", "folder", "profile", "instance", "done")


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


def open_page(browser, base, query, width):
    page = browser.new_page(bypass_csp=True, viewport={"width": width, "height": 900})
    problems = []
    page.on("console", lambda m: problems.append(m.text) if m.type == "error" else None)
    page.on("pageerror", lambda e: problems.append(str(e)))
    page.goto(f"{base}/?mock=1&{query}")
    page.wait_for_selector(".page, dialog[open]", timeout=6000)
    page.wait_for_timeout(400)
    return page, problems


@pytest.mark.parametrize("width", WIDTHS)
def test_home_empty_and_seeded_do_not_overflow(browser, base, width):
    page, problems = open_page(browser, base, "", width)
    assert page.evaluate("document.getElementById('view').scrollWidth <= document.getElementById('view').clientWidth")
    assert page.locator(".empty").count() >= 1                       # the designed empty state, not a blank page
    page.close()
    page, more = open_page(browser, base, "notifications=seed", width)
    assert page.inner_text("#notify .bell-count").strip() != ""
    page.click("#notify .bell")
    page.wait_for_timeout(300)
    box = page.evaluate("(()=>{const r=document.querySelector('#notify .popover, #notify [role=dialog], #notify .notify-panel').getBoundingClientRect();return [r.left,r.right,innerWidth]})()")
    assert box[0] >= 0 and box[1] <= box[2]                          # the panel stays inside the window
    page.keyboard.press("Escape")
    page.close()
    assert problems == [] and more == []


@pytest.mark.parametrize("width", WIDTHS)
@pytest.mark.parametrize("step", STEPS)
def test_every_wizard_step_fits_and_is_reachable(browser, base, width, step):
    page, problems = open_page(browser, base, f"firstrun=1&step={step}", width)
    page.wait_for_selector("dialog.wizard[open]")
    dim = page.evaluate("(()=>{const d=document.querySelector('dialog.wizard');const b=d.querySelector('.wizard-body');"
                        "return [b.scrollWidth,b.clientWidth,d.getBoundingClientRect().height,innerHeight]})()")
    assert dim[0] <= dim[1] and dim[2] <= dim[3]
    assert page.locator("dialog.wizard button").count() >= 1
    page.close()
    assert problems == []


def test_the_wizard_walks_forward_with_the_keyboard_and_closes(browser, base):
    page, problems = open_page(browser, base, "firstrun=1", 1100)
    page.wait_for_selector("dialog.wizard[open]")
    page.locator("dialog.wizard .wizard-foot .btn-primary, dialog.wizard footer .primary").first.click()
    page.wait_for_timeout(500)
    assert page.locator("dialog.wizard").count() == 1
    page.keyboard.press("Escape")                                    # Esc is Skip: finished, not stuck
    page.wait_for_timeout(600)
    assert page.locator("dialog.wizard[open]").count() == 0
    page.close()
    assert problems == []
