"""The task tray must open on click even while progress events arrive constantly."""
import pytest

from vortexmc.core.paths import ui_dir

playwright = pytest.importorskip("playwright.sync_api")

FEED = """async () => {
  const { store } = await import('./js/store.js');
  let p = 0;
  window.__feed = setInterval(() => { p = (p + 0.002) % 1;
    store.set((s) => ({ tasks: { t1: { id: 't1', name: 'Installing Horizon', state: 'running', progress: p, message: 'x', started: 1, finished: null, cancellable: true } } })); }, 16);
}"""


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


def test_pill_opens_when_pressed_on_the_icon_during_constant_updates(browser, base):
    page = browser.new_page(viewport={"width": 1100, "height": 900})
    page.goto(f"{base}/?mock=1#/")
    page.wait_for_selector(".page")
    page.evaluate(FEED)
    page.wait_for_selector("#task-pill > button")
    page.wait_for_timeout(200)
    opened = 0
    for _ in range(12):
        box = page.locator("#task-pill > button").bounding_box()
        page.mouse.move(box["x"] + 22, box["y"] + box["height"] / 2)   # over the icon
        page.mouse.down()
        page.wait_for_timeout(80)                                         # several progress events land mid-press
        page.mouse.up()
        page.wait_for_timeout(40)
        if page.evaluate("!document.querySelector('.task-pop').hidden"):
            opened += 1
        page.evaluate("document.querySelector('#task-pill > button').click()")   # close again
    assert opened == 12
    page.close()


def test_pill_icon_is_never_replaced_by_progress_events(browser, base):
    page = browser.new_page(viewport={"width": 1100, "height": 900})
    page.goto(f"{base}/?mock=1#/")
    page.wait_for_selector(".page")
    page.evaluate(FEED)
    page.wait_for_selector("#task-pill > button svg")
    kept = page.evaluate("""async () => {
      const icon = document.querySelector('#task-pill > button svg');
      await new Promise((r) => setTimeout(r, 400));
      return icon.isConnected && icon === document.querySelector('#task-pill > button svg');
    }""")
    assert kept
    page.close()
