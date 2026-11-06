"""The Packs page in headless Chromium (mock backend): tabs, order by keyboard and buttons, banners, presets, drop, layout."""
import pytest

from vortexmc.core.paths import ui_dir

playwright = pytest.importorskip("playwright.sync_api")
MAKE = "window.pywebview.api.create_instance({ type: 'vanilla', name: 'Packs', version: '26.3', loader: %s }).then(r => r.data.id)"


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


def open_packs(browser, base, query="", width=1100, loader="'fabric'", tab="", kind=None):
    ctx = browser.new_context(viewport={"width": width, "height": 800}, bypass_csp=True)
    page = ctx.new_page()
    page.errors = []
    page.on("pageerror", lambda e: page.errors.append(str(e)))
    page.goto(f"{base}/?mock=1{query}")
    page.wait_for_function("window.pywebview && document.querySelector('.nav, nav, aside')")
    make = kind or MAKE % loader
    iid = page.evaluate(make)
    page.evaluate(f"location.hash = '#/packs?id={iid}{tab}'")
    page.wait_for_selector(".pack-card")
    page.iid = iid
    return page


def names(page):
    return page.eval_on_selector_all(".pack-list >> nth=0 >> .pack-row .list-main > span:first-child", "els => els.map(e => e.textContent)")


def test_lists_in_priority_order_with_every_mark(browser, base):
    p = open_packs(browser, base)
    assert names(p)[:3] == ["Soft Stones", "Quiet GUI", "Warm Leaves"]
    text = p.inner_text(".pack-card")
    for want in ("Made for an older game", "Made for a newer game", "Modified since install", "Damaged"):
        assert want.lower() in text.lower(), want
    assert p.locator('.pack-card .mod-verified[aria-label^="Hash verified"]').count() > 0    # the good result is a quiet mark since P7
    assert not p.errors


def test_keyboard_and_buttons_reorder(browser, base):
    p = open_packs(browser, base)
    p.click('[aria-label="Lower Soft Stones"]')
    p.wait_for_function("document.querySelector('.pack-row .list-main span').textContent === 'Quiet GUI'")
    assert p.evaluate("document.activeElement.getAttribute('aria-label')") == "Lower Soft Stones"
    p.keyboard.press("Alt+ArrowDown")
    p.wait_for_function("[...document.querySelectorAll('.pack-row .list-main > span:first-child')][2].textContent === 'Soft Stones'")
    assert "place 3 of 3" in p.evaluate("new Promise(r => requestAnimationFrame(() => requestAnimationFrame(() => r(document.getElementById('live-polite').textContent))))")
    assert p.is_disabled('[aria-label="Lower Soft Stones"]')
    assert not p.errors


def test_drag_a_row(browser, base):
    p = open_packs(browser, base)
    p.get_by_role("button", name="Update to 2.0").first.wait_for()    # the update check redraws the rows
    p.wait_for_timeout(500)                                           # the page's entry motion moves them too
    rows = p.locator("ul.pack-list .pack-row")
    rows.nth(2).drag_to(rows.nth(0))
    p.wait_for_function("document.querySelector('.pack-row .list-main span').textContent === 'Warm Leaves'")


def test_turn_on_remove_undo_update(browser, base):
    p = open_packs(browser, base)
    p.get_by_role("button", name="Update to 2.0").first.click()
    p.wait_for_selector(".mods-last")
    p.click('[aria-label="Remove Quiet GUI"]')
    p.get_by_role("button", name="Undo").last.click()
    p.wait_for_function("[...document.querySelectorAll('.pack-row')].some(r => r.textContent.includes('Quiet GUI'))")
    assert not p.errors


def test_shader_tab_offers_iris_then_presets(browser, base):
    p = open_packs(browser, base, tab="&tab=shader")
    p.wait_for_selector("text=Install Iris 1.8.2 and Sodium")
    assert p.get_by_role("button", name="Use").first.is_disabled()
    p.get_by_role("button", name="Install Iris 1.8.2 and Sodium").click()
    p.wait_for_selector(".card >> text=Presets", timeout=8000)
    p.get_by_role("button", name="Use").first.click()
    p.wait_for_selector("text=Active: Lumen Shaders")
    p.fill("#preset-name", "Evening")
    p.get_by_role("button", name="Save preset").click()
    p.wait_for_selector("text=Evening")
    p.get_by_role("button", name="Turn off").click()
    p.wait_for_selector("text=No pack active")
    p.get_by_role("button", name="Apply").click()
    p.wait_for_selector("text=Active: Lumen Shaders")
    p.get_by_role("button", name="Go back").click()
    p.wait_for_selector("text=No pack active")
    assert not p.errors


@pytest.mark.parametrize("loader,text", [("'forge'", "Open optifine.net"), ("''", "Open instance")])
def test_other_banners(browser, base, loader, text):
    p = open_packs(browser, base, loader=loader, tab="&tab=shader")
    p.wait_for_selector(f"text={text}")


def test_hostile_text_stays_text(browser, base):
    p = open_packs(browser, base)
    p.evaluate("""async (iid) => {
      const api = window.pywebview.api;
      await api.add_pack_dropped(iid, 'resourcepack', '<img src=x onerror=window.__pwned=1>.zip', '');
      location.hash = '#/instances'; }""", p.iid)
    p.wait_for_timeout(200)
    p.evaluate(f"location.hash = '#/packs?id={p.iid}'")
    p.wait_for_selector("text=<img src=x onerror=window.__pwned=1>")
    assert p.evaluate("window.__pwned") is None and p.locator(".pack-row img[src=x]").count() == 0


def test_dropping_a_file_adds_it(browser, base):
    p = open_packs(browser, base)
    p.evaluate("""() => { const dt = new DataTransfer(); dt.items.add(new File(['x'], 'Dropped.zip', { type: 'application/zip' }));
      const panel = document.getElementById('packs-panel');
      panel.dispatchEvent(new DragEvent('dragover', { dataTransfer: dt, bubbles: true, cancelable: true }));
      panel.dispatchEvent(new DragEvent('drop', { dataTransfer: dt, bubbles: true, cancelable: true })); }""")
    p.wait_for_selector("text=Added Dropped.zip")


def test_empty_and_horizon(browser, base):
    p = open_packs(browser, base, query="&packs=empty")
    p.wait_for_selector("text=No resource packs yet")
    p = open_packs(browser, base, tab="&tab=shader", kind="window.pywebview.api.create_instance({ type: 'horizon', name: 'Hz', channel: 'native' }).then(r => r.data.id)")
    p.wait_for_selector("text=Golden Hour")
    assert p.locator("text=This instance cannot run shader packs").count() == 0


@pytest.mark.parametrize("width", [900, 1100, 1400])
@pytest.mark.parametrize("theme", ["dark", "glass-light", "high-contrast"])
def test_no_overflow(browser, base, width, theme):
    p = open_packs(browser, base, query=f"&theme={theme}", width=width)
    assert p.evaluate("document.documentElement.scrollWidth <= window.innerWidth")
    over = p.evaluate("[...document.querySelectorAll('.pack-row')].filter(r => r.scrollWidth > r.clientWidth + 1).length")
    assert over == 0
