"""M18 accessibility and responsive rules in headless Chromium (mock backend, CSP on)."""
import json
import shutil
import subprocess

import pytest

from vortexmc.core.paths import ui_dir
from vortexmc.core.uiserver import UIServer

playwright = pytest.importorskip("playwright.sync_api")

PAGES = ("/", "/instances", "/instance", "/horizon", "/discover", "/accounts", "/skin", "/settings", "/trash", "/security", "/design")
THEMES = ("dark", "light", "amoled", "glass-dark", "glass-light", "high-contrast")
TARGETS = """() => {
  const small = [];
  for (const e of document.querySelectorAll('a[href], button, input, select, textarea, [role=tab], [role=switch], [tabindex="0"]')) {
    if (e.closest('[hidden], [inert]') || (e.tagName === 'INPUT' && e.type === 'file') || getComputedStyle(e).visibility === 'hidden') continue;
    const box = (e.tagName === 'INPUT' && ['checkbox', 'radio'].includes(e.type)) ? e.closest('label') ?? e : e;
    const r = box.getBoundingClientRect();
    if (!r.width || !r.height || r.right < 0 || (box.tagName === 'A' && getComputedStyle(box).display === 'inline')) continue;
    if (r.width < 24 || r.height < 24) small.push(`${box.tagName}.${box.className} ${Math.round(r.width)}x${Math.round(r.height)}`);
  }
  return small;
}"""
OVERFLOW = """() => { const v = document.getElementById('view'), d = document.documentElement;
  return [d.scrollWidth - d.clientWidth, v.scrollWidth - v.clientWidth]; }"""
NAMES = """() => [...document.querySelectorAll('button, a[href], input:not([type=hidden]), select, textarea')].filter((e) => {
  if (e.closest('[hidden]') || !e.getClientRects().length) return false;
  const text = (e.textContent ?? '').trim() || e.getAttribute('aria-label') || e.getAttribute('title') || e.getAttribute('placeholder') || e.labels?.[0]?.textContent?.trim();
  return !text;
}).map((e) => e.outerHTML.slice(0, 120))"""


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


def open_app(browser, base, width=1100, extra="", dpr=1):
    ctx = browser.new_context(viewport={"width": width, "height": 800}, device_scale_factor=dpr)
    page = ctx.new_page()
    page.problems = []
    page.on("pageerror", lambda e: page.problems.append(str(e)))
    page.goto(f"{base}/index.html?mock=1&seed=1&motion=reduced&skin=0{extra}")
    page.wait_for_selector("#view .page, #view .scene", timeout=15000)
    page.wait_for_function("() => window.__vxMarks", timeout=15000)
    return page


def visit(page, path):
    if path == "/instance":
        inst = page.evaluate("async () => (await window.pywebview.api.list_instances()).data.instances.find((i) => i.loader)?.id")
        path = f"/instance?id={inst}"
    page.evaluate("(p) => { location.hash = '#' + p; }", path)
    page.wait_for_function("() => !document.getElementById('view').hasAttribute('aria-busy')")
    page.wait_for_timeout(350)


@pytest.mark.parametrize("width", (900, 1100, 1400, 1920, 2560))
def test_no_horizontal_scroll_and_big_enough_targets(browser, base, width):
    page = open_app(browser, base, width)
    for path in PAGES:
        visit(page, path)
        assert max(page.evaluate(OVERFLOW)) <= 0, (width, path)
        assert page.evaluate(TARGETS) == [], (width, path)
        assert page.evaluate(NAMES) == [], (width, path)
    assert page.problems == []
    page.context.close()


@pytest.mark.parametrize("width", (900, 1100))
def test_text_40_percent_longer_still_fits(browser, base, width):
    page = open_app(browser, base, width, "&pseudo=1")
    for path in PAGES:
        visit(page, path)
        assert max(page.evaluate(OVERFLOW)) <= 0, path
    page.context.close()


@pytest.mark.parametrize("dpr", (1.5, 2))
def test_hidpi_layout_is_the_same(browser, base, dpr):
    page = open_app(browser, base, 1100, dpr=dpr)
    for path in ("/", "/discover", "/settings"):
        visit(page, path)
        assert max(page.evaluate(OVERFLOW)) <= 0
    page.context.close()


def test_skip_link_is_first_and_moves_focus_to_the_page(browser, base):
    ctx = browser.new_context(viewport={"width": 1100, "height": 800})
    page = ctx.new_page()
    page.goto(f"{base}/index.html?mock=1&seed=1&motion=reduced#/settings")
    page.wait_for_selector("#view [data-key]")
    page.keyboard.press("Tab")
    assert page.evaluate("document.activeElement.id") == "skip-link"
    page.keyboard.press("Enter")
    assert page.evaluate("document.activeElement.id") == "view" and page.evaluate("location.hash") == "#/settings"
    page.context.close()


def test_tab_walks_the_page_with_a_visible_ring(browser, base):
    page = open_app(browser, base)
    visit(page, "/settings")
    page.evaluate("document.getElementById('skip-link').focus()")
    seen = 0
    for _ in range(40):
        page.keyboard.press("Tab")
        info = page.evaluate("""() => { const e = document.activeElement; const c = getComputedStyle(e); const sib = e.matches('input') ? e.nextElementSibling : null; const s = sib ? getComputedStyle(sib) : null;
          return { tag: e.tagName, ring: c.outlineStyle !== 'none' || c.boxShadow !== 'none' || (s && s.outlineStyle !== 'none') || e.matches('.input, .select, .textarea') }; }""")
        if info["tag"] == "BODY":
            continue
        seen += 1
        assert info["ring"], info
    assert seen >= 30
    page.context.close()


def test_page_change_is_announced_and_focus_lands_on_the_page(browser, base):
    page = open_app(browser, base)
    visit(page, "/discover")
    page.wait_for_function("() => document.getElementById('live-polite').textContent === 'Discover'")
    assert page.evaluate("document.activeElement.id") == "view"
    assert page.evaluate("document.getElementById('view').hasAttribute('aria-live')") is False
    page.context.close()


def test_a_toast_is_announced_once_and_errors_interrupt(browser, base):
    page = open_app(browser, base)
    page.evaluate("import('./js/components/toast.js').then((m) => m.toast.error('Boom'))")
    page.wait_for_function("() => document.getElementById('live-assert').textContent === 'Boom'")
    assert page.locator("#toasts [role]").count() == 0
    page.context.close()


def test_menus_open_with_focus_inside_and_close_on_escape(browser, base):
    page = open_app(browser, base)
    chip = page.locator(".account-chip")
    chip.click()
    assert page.evaluate("document.activeElement.closest('.account-menu') !== null")
    page.keyboard.press("ArrowDown")
    assert page.evaluate("document.activeElement.closest('.account-menu') !== null")
    page.keyboard.press("Escape")
    page.wait_for_selector(".account-menu", state="detached")
    assert page.evaluate("document.activeElement.classList.contains('account-chip')")
    page.locator("#task-pill button").first.click()
    page.keyboard.press("Escape")
    page.wait_for_selector(".task-pop", state="detached")
    page.context.close()


def test_dialog_keeps_tab_inside_and_gives_focus_back(browser, base):
    page = open_app(browser, base)
    page.locator("#palette-button button").focus()
    page.keyboard.press("?")
    page.wait_for_selector("dialog[open]")
    for _ in range(6):
        page.keyboard.press("Tab")
        assert page.evaluate("document.activeElement.closest('dialog') !== null")
    page.keyboard.press("Escape")
    page.wait_for_selector("dialog", state="detached")
    assert page.evaluate("document.activeElement.closest('#palette-button') !== null")
    page.context.close()


def test_os_reduced_transparency_turns_glass_solid(browser, base):
    ctx = browser.new_context(viewport={"width": 1100, "height": 800})
    page = ctx.new_page()
    cdp = ctx.new_cdp_session(page)
    cdp.send("Emulation.setEmulatedMedia", {"features": [{"name": "prefers-reduced-transparency", "value": "reduce"}]})
    page.goto(f"{base}/index.html?mock=1&seed=1&theme=glass-dark&skin=0")
    page.wait_for_selector("#view .page, #view .scene")
    assert page.evaluate("document.documentElement.dataset.transparency") == "reduced"
    assert page.evaluate("getComputedStyle(document.querySelector('.sidebar')).backdropFilter") == "none"
    ctx.close()


def test_os_reduced_motion_is_honored(browser, base):
    ctx = browser.new_context(viewport={"width": 1100, "height": 800}, reduced_motion="reduce")
    page = ctx.new_page()
    page.goto(f"{base}/index.html?mock=1&seed=1&skin=0")
    page.wait_for_selector("#view .page, #view .scene")
    assert page.evaluate("parseFloat(getComputedStyle(document.querySelector('.btn')).transitionDuration)") < 0.01
    ctx.close()


def test_high_contrast_theme_applies_and_is_offered(browser, base):
    page = open_app(browser, base, extra="&theme=high-contrast")
    page.locator(".skip-link").count()
    assert page.evaluate("getComputedStyle(document.body).backgroundColor") == "rgb(0, 0, 0)"
    assert page.evaluate("getComputedStyle(document.documentElement).getPropertyValue('--focus-width').trim()") == "3px"
    visit(page, "/settings")
    page.locator("[data-key='theme-high-contrast']").click()
    assert page.evaluate("document.documentElement.dataset.theme") == "high-contrast"
    page.context.close()


def test_long_list_is_windowed_and_keeps_keyboard_focus(browser, base):
    page = open_app(browser, base)
    page.evaluate("""async () => {
      const { virtualList } = await import('./js/components/vlist.js');
      const { h } = await import('./js/components/dom.js');
      const items = Array.from({ length: 800 }, (_, i) => ({ id: i }));
      const box = h('div', { style: { height: '300px', overflowY: 'auto' }, id: 'vl' });
      document.getElementById('view').prepend(box);
      const list = virtualList({ estimate: 30, label: 'Test', key: (x) => x.id, render: (x) => h('div', {}, h('button', { type: 'button', class: 'btn' }, `Row ${x.id}`)) });
      box.append(list.el); list.setItems(items); list.attach(); window.__vl = list;
    }""")
    page.wait_for_selector("#vl button")
    assert page.locator("#vl button").count() < 80
    assert page.get_attribute("#vl [role=listitem] >> nth=0", "aria-setsize") == "800"
    full = page.evaluate("document.getElementById('vl').scrollHeight")
    assert full > 800 * 30
    page.locator("#vl button").first.focus()
    for _ in range(45):
        page.keyboard.press("Tab")
    assert page.evaluate("document.activeElement.textContent") == "Row 45"
    page.evaluate("document.getElementById('vl').scrollTop = 23000")
    page.wait_for_function("() => document.querySelector('#vl').textContent.includes('Row 7')")
    assert page.evaluate("document.activeElement.textContent") == "Row 45"  # the focused row is kept
    page.context.close()


def test_window_math_in_node():
    if not shutil.which("node"):
        pytest.skip("node not installed")
    uri = (ui_dir() / "js" / "components" / "vlist.js").as_uri()
    code = """globalThis.document = { createElement: () => ({}) };
const { windowFor } = await import(%r);
console.log(JSON.stringify([windowFor([0, 10, 20, 30, 40], 0, 15), windowFor([0, 10, 20, 30, 40], 25, 25), windowFor([0, 10, 20, 30, 40], -50, 500), windowFor([0], 0, 10)]));""" % uri
    res = subprocess.run(["node", "--input-type=module", "-e", code], capture_output=True, text=True, timeout=30)
    assert res.returncode == 0, res.stderr
    assert json.loads(res.stdout) == [[0, 2], [2, 3], [0, 4], [0, 0]]
