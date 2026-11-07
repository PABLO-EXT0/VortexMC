"""P1 in a real browser (mock mode): first paint, the switcher, the editor, the guard, bindings, the crossfade."""
import json
import threading
from functools import partial
from http.server import SimpleHTTPRequestHandler, ThreadingHTTPServer

import pytest

from vortexmc.core.paths import ui_dir

sync = pytest.importorskip("playwright.sync_api")


class Quiet(SimpleHTTPRequestHandler):
    def log_message(self, *args):
        pass


@pytest.fixture(scope="module")
def base():
    server = ThreadingHTTPServer(("127.0.0.1", 0), partial(Quiet, directory=str(ui_dir())))
    threading.Thread(target=server.serve_forever, daemon=True).start()
    yield f"http://127.0.0.1:{server.server_address[1]}"
    server.shutdown()


@pytest.fixture(scope="module")
def browser():
    with sync.sync_playwright() as p:
        try:
            b = p.chromium.launch()
        except sync.Error:
            pytest.skip("no Chromium")
        yield b
        b.close()


@pytest.fixture
def page(browser, base):
    tab = browser.new_page(viewport={"width": 1280, "height": 860})
    tab.errors = []
    tab.on("pageerror", lambda e: tab.errors.append(str(e)))
    tab.base = base
    yield tab
    assert not tab.errors
    tab.close()


def open_app(tab, query="", route="/"):
    tab.goto(f"{tab.base}/index.html?mock=1&seed=1&skin=0{query}#{route}")
    tab.wait_for_selector(".preset-chip")
    tab.wait_for_timeout(150)


def css(tab, name):
    return tab.evaluate(f"getComputedStyle(document.documentElement).getPropertyValue('{name}').trim()")


def ui(tab):
    return tab.evaluate("import('/js/store.js').then((m) => m.store.get().config.ui)")


def saved(tab, predicate="true"):
    tab.wait_for_function(f"import('/js/api.js').then(async (m) => {{ const ui = (await m.api.get_config()).ui; return {predicate}; }})")


def test_first_paint_is_themed_before_any_module_runs(browser, base):
    tab = browser.new_page()
    tab.route("**/js/app.js", lambda r: r.abort())
    tab.goto(f"{base}/index.html?theme=light&accent=%23f7a830&hue=210&strength=50&scale=110")
    root = "document.documentElement"
    assert tab.evaluate(f"{root}.dataset.theme") == "light" and tab.evaluate(f"{root}.dataset.surface") == "solid"
    assert css(tab, "--accent") == "#aa5f04" and css(tab, "--on-accent") == "#ffffff"
    assert css(tab, "--bg") != "#f1f5f8" and css(tab, "--ui-scale") == "1.1"
    tab.close()


def test_defaults_are_the_approved_values(page):
    open_app(page)
    assert css(page, "--accent") == "#f7a830" and css(page, "--bg") == "#081116"
    assert page.evaluate("getComputedStyle(document.body).fontFamily").startswith('"Onest')
    assert page.inner_text(".preset-chip-name") == "Ember"
    assert page.evaluate("document.fonts.load('600 28px \"Bricolage Grotesque Variable\"').then((f) => f.length > 0)")


def test_tokens_resolve_inside_the_hero(page):
    open_app(page)
    assert page.evaluate("""() => { const s = document.createElement('div'); s.className = 'scene'; document.body.append(s);
      const c = getComputedStyle(s); const out = c.getPropertyValue('--text-1').trim() !== ''; s.remove(); return out; }""")


def test_chip_menu_switches_and_keyboard_walks_it(page):
    open_app(page, route="/instances")
    page.click(".preset-chip")
    assert page.evaluate("document.getElementById(document.activeElement.getAttribute('aria-activedescendant')).getAttribute('aria-checked')") == "true"
    page.keyboard.press("ArrowDown")
    page.keyboard.press("Enter")
    page.wait_for_function("document.documentElement.dataset.theme === 'glass-light'")
    saved(page, "ui.preset_id === 'glass-dawn'")
    assert page.inner_text(".preset-chip-name") == "Glass Dawn"
    assert page.evaluate("document.documentElement.dataset.surface") == "glass"
    page.click(".preset-chip")
    page.keyboard.press("Escape")
    page.wait_for_selector(".preset-menu", state="detached")
    assert page.evaluate("document.activeElement.classList.contains('preset-chip')")


def test_shortcuts_step_through_presets(page):
    open_app(page, route="/instances")
    page.keyboard.press("Alt+4")
    page.wait_for_function("document.querySelector('.preset-chip-name').textContent === 'Moss'")
    page.keyboard.press("Control+Alt+ArrowRight")
    page.wait_for_function("document.querySelector('.preset-chip-name').textContent === 'Monochrome'")
    assert css(page, "--bg") == "#101010"
    page.keyboard.press("Control+Alt+ArrowLeft")
    page.wait_for_function("document.querySelector('.preset-chip-name').textContent === 'Moss'")
    assert css(page, "--bg") not in ("#101010", "#081116")   # Moss tints


def test_settings_follow_a_switch_made_elsewhere(page):
    open_app(page, route="/settings")
    page.keyboard.press("Alt+3")
    page.wait_for_function("document.querySelector('[data-key=\"theme-glass-dark\"]').getAttribute('aria-pressed') === 'true'")
    assert page.input_value("[data-key='accent-hex']") == "#3ec9c1"


def test_switch_is_a_short_crossfade_without_a_layout_jump(page):
    open_app(page, route="/settings")
    box = "JSON.stringify(document.querySelector('.topbar').getBoundingClientRect())"
    before = page.evaluate(box)
    longest = page.evaluate("""async () => { const m = await import('/js/preset_engine.js'); m.applyPreset('dusk');
      await new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r)));
      const list = document.getAnimations().filter((a) => String(a.effect.pseudoElement).includes('view-transition'));
      const out = Math.max(0, ...list.map((a) => a.effect.getComputedTiming().endTime));
      await Promise.all(list.map((a) => a.finished.catch(() => {}))); return out; }""")
    assert 0 < longest <= 220
    assert page.evaluate(box) == before


def test_reduced_motion_switches_at_once(page):
    open_app(page, "&motion=reduced", "/instances")
    page.keyboard.press("Alt+6")
    assert page.evaluate("document.getAnimations().filter((a) => String(a.effect.pseudoElement).includes('view-transition')).length") == 0
    page.wait_for_function("document.querySelector('.preset-chip-name').textContent === 'Dusk'")


def test_palette_lists_presets(page):
    open_app(page, route="/instances")
    page.keyboard.press("Control+k")
    page.wait_for_selector(".palette-input")
    page.fill(".palette-input", "preset moss")
    page.wait_for_selector(".palette-item")
    page.keyboard.press("Enter")
    page.wait_for_function("document.querySelector('.preset-chip-name').textContent === 'Moss'")


def test_save_rename_reorder_delete_preset(page):
    open_app(page, route="/settings")
    def add(name):
        page.click("[data-key='preset-save']")
        page.fill("[data-key='name-input']", name)
        page.click("[data-key='name-save']")
        page.wait_for_selector(f".preset-row:has-text('{name}')")
    add("One")
    add("Two")
    ids = [p["id"] for p in ui(page)["presets"]]
    page.click(f"[data-key='up-{ids[1]}']")
    page.wait_for_function(f"document.querySelector('[data-key=\"up-{ids[1]}\"]').disabled")
    page.focus(f"[data-key='down-{ids[1]}']")
    page.keyboard.press("Alt+ArrowDown")
    saved(page, f"ui.presets[1]?.id === {json.dumps(ids[1])}")
    page.click(f"[data-key='rename-{ids[0]}']")
    page.fill("[data-key='name-input']", "<b>")
    page.click("[data-key='name-save']")
    assert page.is_visible(".dialog .field-error")
    page.fill("[data-key='name-input']", "Renamed")
    page.click("[data-key='name-save']")
    page.wait_for_selector(".preset-row:has-text('Renamed')")
    page.click(f"[data-key='delete-{ids[0]}']")
    page.click(".dialog .btn-danger")
    saved(page, "ui.presets.length === 1")
    assert page.is_visible(f"[data-preset='{ids[1]}']")


def test_builtin_presets_are_read_only_but_duplicable(page):
    open_app(page, route="/settings")
    assert page.locator("[data-key='rename-ember'], [data-key='delete-ember']").count() == 0
    page.click("[data-key='dup-ember']")
    page.click("[data-key='name-save']")
    saved(page, "ui.presets.length === 1 && ui.presets[0].values.accent === '#f7a830'")


def test_editor_previews_live_and_close_puts_the_look_back(page):
    open_app(page, route="/settings")
    start = css(page, "--bg")
    page.click("[data-key='theme-customize']")
    page.wait_for_selector(".theme-editor")
    page.evaluate("""() => { const s = document.querySelector('[data-key="te-tint_strength"]'); s.value = 80; s.dispatchEvent(new Event('input', { bubbles: true })); }""")
    tinted = css(page, "--bg")
    assert tinted != start
    page.click("a.nav-item[href='#/instances'], [data-nav-id='instances']", timeout=2000) if page.locator("a.nav-item[href='#/instances']").count() else None
    assert page.is_visible(".theme-editor")       # stays open beside the real UI
    assert page.evaluate("document.querySelector('.main').getBoundingClientRect().right <= document.querySelector('.theme-editor').getBoundingClientRect().left")
    page.focus("[data-key='te-name']")
    page.keyboard.press("Escape")
    page.wait_for_selector(".theme-editor", state="detached")
    page.wait_for_function(f"getComputedStyle(document.documentElement).getPropertyValue('--bg').trim() === {json.dumps(start)}")


def test_guard_blocks_saving_an_unreadable_look_and_save_stores_a_theme(page):
    open_app(page, route="/settings")
    page.click("[data-key='theme-customize']")
    page.fill("[data-key='te-accent']", "#000080")
    assert page.is_disabled("[data-key='te-save']")
    assert "needs" in page.inner_text("[data-key='te-guard']")
    page.fill("[data-key='te-accent']", "#7fd18a")
    assert page.is_enabled("[data-key='te-save']")
    page.fill("[data-key='te-name']", "Forest")
    page.click("[data-key='te-save']")
    saved(page, "ui.themes.length === 1 && ui.themes[0].name === 'Forest' && ui.accent === '#7fd18a' && ui.preset_id === ''")
    assert page.is_visible("[data-key='theme-edit']")
    assert page.locator(".theme-card", has_text="Forest").count() == 1


def test_glass_surface_on_any_base_and_solid_fallback(page):
    open_app(page, "&surface=glass", "/instances")
    card = ".instance-card"
    page.wait_for_selector(card)
    # The shell and page panels blur; the repeated instance cards carry the same material without a blur each.
    assert "blur" in page.evaluate("getComputedStyle(document.querySelector('.sidebar')).backdropFilter")
    assert page.evaluate(f"getComputedStyle(document.querySelector('{card}')).backdropFilter") == "none"
    assert "gradient" in page.evaluate(f"getComputedStyle(document.querySelector('{card}')).backgroundImage")
    page.goto(f"{page.base}/index.html?mock=1&seed=1&skin=0&surface=glass&transparency=reduced#/instances")
    page.wait_for_selector(card)
    assert page.evaluate("getComputedStyle(document.querySelector('.sidebar')).backdropFilter") == "none"


def test_sheen_follows_the_pointer_on_glass_only(page):
    open_app(page, "&surface=glass", "/instances")
    page.wait_for_selector(".instance-card")
    page.hover(".instance-card")
    page.wait_for_selector(".instance-card .glass-sheen.is-on", state="attached")
    assert "matrix" in page.evaluate("getComputedStyle(document.querySelector('.glass-sheen i')).transform")
    page.goto(f"{page.base}/index.html?mock=1&seed=1&skin=0#/instances")
    page.wait_for_selector(".instance-card")
    page.hover(".instance-card")
    assert page.locator(".glass-sheen").count() == 0


def test_instance_binding_applies_on_its_page_and_returns(page):
    open_app(page, route="/instances")
    start = css(page, "--bg")
    instance = page.evaluate("import('/js/api.js').then(async (m) => (await m.api.list_instances()).instances[0].id)")
    page.evaluate("async (id) => { const m = await import('/js/preset_engine.js'); m.bindPreset(id, 'moss'); }", instance)
    saved(page, f"ui.instance_presets[{json.dumps(instance)}] === 'moss'")
    page.evaluate("(id) => { location.hash = `#/instance?id=${id}`; }", instance)
    page.wait_for_function(f"getComputedStyle(document.documentElement).getPropertyValue('--bg').trim() !== {json.dumps(start)}")
    assert ui(page)["preset_id"] == "ember"        # a layer, never saved
    page.click(".preset-chip")
    page.click("[data-key='preset-default']")
    page.wait_for_function(f"getComputedStyle(document.documentElement).getPropertyValue('--bg').trim() === {json.dumps(start)}")
    page.evaluate("location.hash = '#/instances'")
    page.wait_for_timeout(100)
    assert css(page, "--bg") == start


def test_instance_page_offers_the_binding(page):
    open_app(page, route="/instances")
    page.wait_for_selector(".instance-card")
    instance = page.evaluate("import('/js/api.js').then(async (m) => (await m.api.list_instances()).instances[0].id)")
    page.evaluate("(id) => { location.hash = `#/instance?id=${id}&tab=settings`; }", instance)
    page.wait_for_selector("[data-key='instance-preset']")
    page.select_option("[data-key='instance-preset']", "dusk")
    saved(page, f"ui.instance_presets[{json.dumps(instance)}] === 'dusk'")
    page.wait_for_function("document.querySelector('.preset-chip-name').textContent === 'Dusk'")


def test_auto_tint_follows_the_instance_and_leaves_the_saved_hue(page):
    open_app(page, route="/instances")
    start = css(page, "--bg")
    instance = page.evaluate("import('/js/api.js').then(async (m) => (await m.api.list_instances()).instances[0].id)")
    page.evaluate("(id) => { location.hash = `#/instance?id=${id}`; }", instance)
    page.evaluate("import('/js/theme.js').then((m) => m.commit({ tint_auto: 'instance' }))")
    page.wait_for_function(f"getComputedStyle(document.documentElement).getPropertyValue('--bg').trim() !== {json.dumps(start)}")
    assert ui(page)["tint_strength"] == 0
    page.evaluate("location.hash = '#/instances'")
    page.wait_for_function(f"getComputedStyle(document.documentElement).getPropertyValue('--bg').trim() === {json.dumps(start)}")


def test_a_low_contrast_theme_file_is_refused(page):
    open_app(page, route="/settings")
    bad = json.dumps({"format": "vortexmc-theme", "version": 2, "theme": "dark", "accent": "#000080", "name": "Bad"})
    page.set_input_files("[data-key='theme-import'] ~ input[type=file]", files=[{"name": "bad.vortextheme.json", "mimeType": "application/json", "buffer": bad.encode()}])
    page.wait_for_selector(".toast")
    assert "needs" in page.inner_text(".toast") and ui(page)["themes"] == []


def test_ui_scale_keeps_the_shell_inside_the_window(page):
    page.set_viewport_size({"width": 1400, "height": 800})
    open_app(page, "&scale=125", "/settings")
    assert page.evaluate("document.querySelector('.app').getBoundingClientRect().bottom") <= 800.5
    assert css(page, "--ui-scale") == "1.25"
    page.set_viewport_size({"width": 900, "height": 700})
    page.wait_for_timeout(100)
    assert css(page, "--ui-scale") == "1"          # 900 px is the narrowest layout, so a big scale gives way


@pytest.mark.parametrize("width", [900, 1100, 1400])
@pytest.mark.parametrize("theme", ["dark", "glass-light"])
def test_no_overflow_with_the_new_controls(page, width, theme):
    page.set_viewport_size({"width": width, "height": 800})
    open_app(page, f"&theme={theme}", "/settings")
    page.click("[data-key='theme-customize']")
    page.wait_for_selector(".theme-editor")
    assert page.evaluate("document.documentElement.scrollWidth <= innerWidth")
    page.wait_for_timeout(450)   # it slides in
    assert page.evaluate("document.querySelector('.theme-editor').getBoundingClientRect().right <= innerWidth")
