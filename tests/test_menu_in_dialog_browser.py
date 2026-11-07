"""A select (or any menu) opened inside a modal dialog must paint above it and take clicks.

showModal() puts the dialog in the top layer and makes the rest of the page inert, so a list appended to <body> ends up
behind it (always on WebView2/Windows) and cannot be clicked. Menus mount inside the dialog as top-layer popovers."""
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


OPEN = """async () => {
  const { openDialog } = await import('/js/components/dialog.js');
  const { enhanceSelect } = await import('/js/components/select.js');
  const { h } = await import('/js/components/dom.js');
  const native = h('select', { class: 'select', 'aria-label': 'Loader' }, ['Vanilla', 'Fabric', 'Forge', 'NeoForge', 'Quilt'].map((v) => h('option', { value: v }, v)));
  window.__sel = native;
  openDialog({ title: 'Create instance', body: h('div', { class: 'field' }, enhanceSelect(native, { label: 'Loader' })), actions: [] });
}"""


@pytest.mark.parametrize("width", (900, 1400))
def test_select_list_is_above_and_clickable_inside_a_modal_dialog(browser, base, width):
    page = browser.new_page(bypass_csp=True, viewport={"width": width, "height": 900})
    problems = []
    page.on("pageerror", lambda e: problems.append(str(e)))
    page.goto(f"{base}/?mock=1")
    page.wait_for_selector(".page-head, .page", timeout=5000)
    page.evaluate(OPEN)
    page.click("dialog[open] .select-face")
    page.wait_for_selector(".menu .menu-item", timeout=2000)
    page.wait_for_timeout(400)
    top = page.evaluate("""() => {
      const row = [...document.querySelectorAll('.menu .menu-item')].find((r) => r.textContent.includes('Forge') && !r.textContent.includes('Neo'));
      const b = row.getBoundingClientRect();
      const hit = document.elementFromPoint(b.left + b.width / 2, b.top + b.height / 2);
      return { onTop: !!hit && !!hit.closest('.menu'), open: document.querySelector('.menu').matches(':popover-open') };
    }""")
    assert top["onTop"], "the list is painted under the dialog"
    page.get_by_role("option", name="Forge", exact=True).click()
    assert page.evaluate("window.__sel.value") == "Forge"
    page.wait_for_timeout(300)
    assert page.locator(".menu").count() == 0
    assert page.locator("dialog[open]").count() == 1, "choosing an option must not close the dialog"
    assert not problems
    page.close()
