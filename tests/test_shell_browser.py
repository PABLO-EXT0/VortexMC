"""The app shell in headless Chromium (mock backend). Skipped when Playwright or Chromium is missing."""
import pytest

from vortexmc.core.paths import ui_dir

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


def open_app(browser, base, query="", width=1100, height=800, route="#/instances"):
    page = browser.new_page(viewport={"width": width, "height": height})
    problems = []
    page.on("console", lambda m: problems.append(m.text) if m.type == "error" else None)
    page.on("pageerror", lambda e: problems.append(str(e)))
    page.goto(f"{base}/?mock=1{query}{route}")
    page.wait_for_selector(".nav-item[aria-current]")
    page.wait_for_timeout(350)
    return page, problems


PILL_ON_CURRENT = """(() => {
  const p = document.querySelector('.nav-glide').getBoundingClientRect(), c = document.querySelector('.nav-item[aria-current]').getBoundingClientRect();
  return Math.abs(p.top - c.top) < 1 && Math.abs(p.left - c.left) < 1 && Math.abs(p.height - c.height) < 1;
})()"""


@pytest.mark.parametrize("query", ["", "&nav=top"])
def test_the_pill_follows_the_page_only_by_transform(browser, base, query):
    page, problems = open_app(browser, base, query)
    assert page.evaluate(PILL_ON_CURRENT)
    page.click(".nav-item[data-id='accounts']")
    page.wait_for_timeout(100)
    moving = page.evaluate("document.querySelector('.nav-glide').getAnimations().map((a) => a.transitionProperty)")
    assert moving == ["transform"]
    page.wait_for_timeout(600)
    assert page.evaluate(PILL_ON_CURRENT) and page.inner_text("#page-title") == "Accounts"
    assert problems == []
    page.close()


def test_a_child_page_shows_the_way_back(browser, base):
    page, problems = open_app(browser, base, route="#/design")
    assert page.is_visible("#page-crumb") and page.inner_text(".crumb-link") == "Settings"
    assert page.get_attribute(".nav-item[aria-current]", "data-id") == "settings"
    page.click(".crumb-link")
    page.wait_for_function("location.hash === '#/settings'")
    page.wait_for_timeout(300)
    assert page.is_hidden("#page-crumb")
    assert problems == []
    page.close()


def test_the_top_bar_line_appears_only_when_scrolled(browser, base):
    page, problems = open_app(browser, base, route="#/settings", height=600)
    assert not page.evaluate("document.querySelector('.topbar').classList.contains('is-scrolled')")
    page.evaluate("document.getElementById('view').scrollTop = 200")
    page.wait_for_function("document.querySelector('.topbar').classList.contains('is-scrolled')")
    assert problems == []
    page.close()


def test_pages_move_along_one_axis_and_the_old_one_leaves(browser, base):
    page, problems = open_app(browser, base)
    page.evaluate("""() => { window.__seen = [];
      new MutationObserver(() => { const g = document.querySelector('.page-ghost'); if (g) __seen.push(document.getElementById('view').dataset.axis); })
        .observe(document.getElementById('view'), { childList: true }); }""")
    page.evaluate("location.hash = '#/accounts'")
    page.wait_for_timeout(600)
    page.evaluate("location.hash = '#/instances'")
    page.wait_for_timeout(600)
    assert page.evaluate("__seen.includes('next') && __seen.includes('prev')")
    assert page.evaluate("document.querySelectorAll('#view > *').length") == 1, "the ghost is gone"
    page.evaluate("location.hash = '#/settings'")
    page.wait_for_timeout(80)
    assert page.evaluate("getComputedStyle(document.getElementById('view')).overflowX") == "hidden"
    assert problems == []
    page.close()


def test_reduced_motion_swaps_pages_without_a_ghost(browser, base):
    page, problems = open_app(browser, base, "&motion=reduced")
    page.evaluate("""() => { window.__ghost = 0;
      new MutationObserver(() => { if (document.querySelector('.page-ghost')) __ghost++; }).observe(document.getElementById('view'), { childList: true, subtree: false }); }""")
    page.evaluate("location.hash = '#/accounts'")
    page.wait_for_timeout(300)
    assert page.evaluate("__ghost") == 0
    assert problems == []
    page.close()


def test_rail_collapses_by_transform_and_the_icons_stay(browser, base):
    page, problems = open_app(browser, base, width=1300)
    icon = "document.querySelector('.nav-item .icon').getBoundingClientRect().left"
    before = page.evaluate(icon)
    page.click(".rail-toggle")
    page.wait_for_timeout(60)
    assert abs(page.evaluate(icon) - before) < 1, "the icons do not travel with the rail"
    page.wait_for_timeout(700)
    assert abs(page.evaluate(icon) - before) < 1
    assert page.evaluate("document.documentElement.dataset.rail") == "compact"
    assert page.evaluate("document.getElementById('sidebar').offsetWidth") == 64
    assert page.evaluate("document.getElementById('sidebar').style.width") == ""
    page.hover(".nav-item[data-id='discover']")
    page.wait_for_selector(".rail-tip.is-shown")
    assert page.inner_text(".rail-tip") == "Discover"
    page.click(".rail-toggle")
    page.wait_for_timeout(700)
    assert page.evaluate("document.getElementById('sidebar').offsetWidth") == 224
    assert page.evaluate("window.pywebview.api.get_config().then((r) => r.data.ui.nav_compact)") is False
    assert problems == []
    page.close()


def test_compact_rail_is_right_before_the_first_paint(browser, base):
    page, problems = open_app(browser, base, "&rail=compact", width=1300)
    assert page.evaluate("document.getElementById('sidebar').offsetWidth") == 64 and problems == []
    page.close()


@pytest.mark.parametrize("width", [900, 1100, 1400])
def test_top_bar_fits_and_never_overlaps(browser, base, width):
    page, problems = open_app(browser, base, width=width)
    boxes = page.evaluate("""['.topbar-lead', '#palette-button', '.topbar-tools'].map((s) => { const r = document.querySelector(s).getBoundingClientRect(); return [r.left, r.right]; })""")
    assert boxes[0][1] <= boxes[1][0] + 0.5 and boxes[1][1] <= boxes[2][0] + 0.5 and boxes[2][1] <= width
    assert page.evaluate("document.documentElement.scrollWidth <= innerWidth") and problems == []
    page.close()


def test_title_bar_stays_off_by_default_and_drives_the_window(browser, base):
    page, problems = open_app(browser, base)
    assert page.is_hidden("#titlebar") and page.locator(".window-grip").count() == 0
    page.close()
    page, problems = open_app(browser, base, "&titlebar=1")
    assert page.is_visible("#titlebar")
    assert page.evaluate("document.querySelector('.app').getBoundingClientRect().bottom <= innerHeight")
    assert page.locator(".titlebar-controls.pywebview-drag-region, .titlebar-controls .pywebview-drag-region").count() == 0
    page.click(".window-btn:nth-child(2)")
    page.wait_for_function("document.documentElement.dataset.maximized === 'on'")
    assert page.get_attribute(".window-btn:nth-child(2)", "aria-label") == "Restore"
    assert page.is_hidden(".grip-e")
    assert problems == []
    page.close()


def test_chip_and_account_use_the_menu_engine_and_leave_with_an_exit(browser, base):
    page, problems = open_app(browser, base)
    page.click(".preset-chip")
    page.wait_for_selector(".menu.preset-menu")
    assert page.get_attribute(".preset-chip", "aria-expanded") == "true"
    page.keyboard.press("Escape")
    assert page.evaluate("document.querySelector('.preset-menu')?.classList.contains('is-closing') ?? true")
    page.wait_for_selector(".preset-menu", state="detached")
    assert page.evaluate("document.activeElement.classList.contains('preset-chip')")
    assert problems == []
    page.close()


def test_bell_panel_floats_and_keeps_its_content(browser, base):
    page, problems = open_app(browser, base, "&notifications=seed")
    page.click("#notify .bell")
    page.wait_for_selector(".notify-pop")
    assert page.evaluate("document.activeElement.classList.contains('notify-pop')")
    page.click("#notify .bell")
    page.wait_for_selector(".notify-pop", state="detached")
    assert page.get_attribute("#notify .bell", "aria-expanded") == "false"
    page.click("#notify .bell")
    page.wait_for_selector(".notify-item")
    assert problems == []
    page.close()


def test_a_toast_shows_above_an_open_dialog(browser, base):
    page, problems = open_app(browser, base)
    out = page.evaluate("""async () => {
      const { openDialog } = await import('./js/components/dialog.js');
      const { toast } = await import('./js/components/toast.js');
      openDialog({ title: 'T', body: 'b', actions: [] });
      toast.info('over the dialog');
      await new Promise((r) => setTimeout(r, 500));
      const r = document.querySelector('.toast').getBoundingClientRect();
      const hit = document.elementFromPoint(r.left + 40, r.top + 10);
      return { top: document.getElementById('toasts').matches(':popover-open'), hit: !!hit?.closest('.toast, dialog') };
    }""")
    assert out["top"] is True
    assert problems == []
    page.close()


def test_the_same_toast_counts_instead_of_stacking(browser, base):
    page, problems = open_app(browser, base)
    out = page.evaluate("""async () => {
      const { toast } = await import('./js/components/toast.js');
      toast.info('same'); toast.info('same'); toast.info('same'); toast.info('other');
      const host = document.getElementById('toasts');
      return { n: host.children.length, count: host.querySelector('.toast-count').textContent };
    }""")
    assert out == {"n": 2, "count": "x3"}
    assert problems == []
    page.close()


def test_the_oldest_toast_leaves_with_its_undo(browser, base):
    page, problems = open_app(browser, base)
    out = page.evaluate("""async () => {
      const { toast, undoLast } = await import('./js/components/toast.js');
      let undone = 0;
      toast.success('undo me', { label: 'Undo', onclick: () => { undone++; } });
      for (const m of ['a', 'b', 'c', 'd']) toast.info(m);
      await new Promise((r) => setTimeout(r, 500));
      return { left: document.querySelectorAll('.toast').length, again: undoLast(), undone };
    }""")
    assert out == {"left": 4, "again": False, "undone": 0}
    assert problems == []
    page.close()


def test_a_dangerous_confirm_starts_on_the_safe_button(browser, base):
    page, problems = open_app(browser, base)
    page.evaluate("import('./js/components/dialog.js').then((m) => { m.confirmDialog({ title: 'Delete', body: 'Gone for good', confirm: 'Delete', danger: true }); })")
    page.wait_for_selector("dialog[open]")
    assert page.evaluate("document.activeElement.textContent") == "Cancel"
    page.keyboard.press("Escape")
    page.wait_for_selector("dialog", state="detached")
    assert problems == []
    page.close()


def test_palette_remembers_what_ran_and_grows_from_the_search_field(browser, base):
    page, problems = open_app(browser, base)
    page.click(".search-pill")
    page.wait_for_selector("dialog.palette[open] .palette-item")
    ox = page.evaluate("getComputedStyle(document.querySelector('dialog.palette')).getPropertyValue('--dlg-ox')")
    assert ox.strip().endswith("px")
    page.fill(".palette-input", "discover")
    page.keyboard.press("Enter")
    page.wait_for_selector("dialog.palette", state="detached")
    page.wait_for_function("location.hash === '#/discover'")
    page.wait_for_timeout(400)
    page.click(".search-pill")
    page.wait_for_selector(".palette-item")
    assert page.inner_text(".palette-group >> nth=0") == "Recent"
    assert page.inner_text(".palette-item >> nth=0").startswith("Discover")
    assert page.locator(".palette-item", has_text="Discover").count() <= 2
    page.keyboard.press("ArrowDown")
    page.wait_for_timeout(300)
    same = page.evaluate("""(() => {
      const g = document.querySelector('.palette-list > .menu-glide').getBoundingClientRect(), s = document.querySelector('.palette-item[aria-selected=true]').getBoundingClientRect();
      return Math.abs(g.top - s.top) < 1;
    })()""")
    assert same
    assert problems == []
    page.close()


def test_gallery_shell_tab(browser, base):
    page, problems = open_app(browser, base, route="#/design?tab=shell")
    page.wait_for_selector(".gx-titlebar")
    assert problems == []
    page.close()
