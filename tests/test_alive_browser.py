"""P3 alive layer in headless Chromium (mock backend): the ambient canvas, pausing, Lite, reduced motion, auto-degrade
with a really busy main thread, pointer effects, sounds wiring, Settings and the gallery tab. Skipped without Chromium."""
import pytest

from vortexmc.core.paths import ui_dir

UI = ui_dir()
playwright = pytest.importorskip("playwright.sync_api")

STATUS = "import('./js/alive/index.js').then((m) => m.aliveStatus())"
ROOT = "(() => { const d = document.documentElement.dataset; return { amb: d.ambient, fx: d.fx, deg: d.degrade, tr: d.transparency }; })()"
BURN = """() => new Promise((done) => {
  const end = performance.now() + 5200;
  const burn = () => {   // a busy main thread while someone uses the app (pointer moves keep the guard measuring)
    window.dispatchEvent(new PointerEvent('pointermove', { clientX: 300, clientY: 300 }));
    const stop = performance.now() + 30; while (performance.now() < stop) {} if (performance.now() < end) requestAnimationFrame(burn); else done();
  };
  requestAnimationFrame(burn);
})"""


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
    server = UIServer(UI)
    url = server.start()
    yield url
    server.stop()


def open_page(browser, base, query="", route="#/instances", **ctx):
    page = browser.new_page(bypass_csp=True, viewport={"width": 1100, "height": 820}, **ctx)
    problems = []
    page.on("console", lambda m: problems.append(m.text) if m.type == "error" else None)
    page.on("pageerror", lambda e: problems.append(str(e)))
    page.goto(f"{base}/?mock=1{query}{route}")
    page.wait_for_selector(".page")
    page.wait_for_timeout(900)
    return page, problems


def test_canvas_paints_behind_the_app_and_pauses_when_the_window_is_left(browser, base):
    page, problems = open_page(browser, base)
    assert page.evaluate(ROOT)["amb"] == "on" and page.evaluate(ROOT)["fx"] == "on"
    z = page.evaluate("[getComputedStyle(document.querySelector('.ambient')).zIndex, getComputedStyle(document.getElementById('app')).zIndex,"
                      " getComputedStyle(document.querySelector('.ambient')).pointerEvents]")
    assert int(z[0]) < int(z[1]) and z[2] == "none"
    s = page.evaluate(STATUS)
    assert s["running"] and s["particles"] > 0 and s["flags"]["particles"] == "embers"
    page.evaluate("window.dispatchEvent(new Event('blur'))")
    page.wait_for_timeout(150)
    assert page.evaluate(STATUS)["running"] is False, "unfocused: nothing runs"
    page.evaluate("window.dispatchEvent(new Event('focus'))")
    page.wait_for_timeout(150)
    assert page.evaluate(STATUS)["running"] is True
    page.close()
    assert problems == []


def test_battery_saver_pauses_and_lite_removes_everything(browser, base):
    page, problems = open_page(browser, base, "&saver=1")
    s = page.evaluate(STATUS)
    assert s["saver"] and not s["running"]
    page.close()
    page, problems2 = open_page(browser, base, "&lite=1")
    assert page.locator(".ambient").count() == 0
    r = page.evaluate(ROOT)
    assert r["fx"] == "off" and r["tr"] == "reduced", "Lite drops blur and pointer effects"
    page.close()
    assert problems == [] and problems2 == []


def test_reduced_motion_paints_once_and_holds_still(browser, base):
    for query, ctx in (("&motion=reduced", {}), ("", {"reduced_motion": "reduce"})):
        page, problems = open_page(browser, base, query, **ctx)
        s = page.evaluate(STATUS)
        assert s["still"] and not s["running"] and s["particles"] == 0
        assert page.evaluate(ROOT)["fx"] == "off" and page.evaluate(ROOT)["amb"] == "on"
        page.close()
        assert problems == []


def test_a_slow_main_thread_steps_effects_down_once_and_says_so_once(browser, base):
    page, problems = open_page(browser, base)
    page.evaluate("window.__told = 0; document.addEventListener('vx:toast', () => { if (document.querySelector('.toast:last-child')?.textContent.includes('Effects were turned down')) __told++; })")
    page.wait_for_timeout(1600)                                 # past the guard's grace period
    page.evaluate(BURN)
    page.wait_for_timeout(200)
    assert page.evaluate(ROOT)["deg"] == "1"
    assert page.evaluate(STATUS)["particles"] == 0, "step 1: particles go first"
    assert page.locator(".toast").filter(has_text="Effects were turned down").count() == 1
    page.wait_for_timeout(4200)                                 # cooldown, then slow again
    page.evaluate(BURN)
    page.wait_for_timeout(300)
    assert page.evaluate(ROOT)["deg"] == "2" and page.evaluate(ROOT)["fx"] == "off", "step 2: parallax and pointer effects"
    assert page.evaluate("__told") == 1, "told once"
    page.evaluate("import('./js/alive/index.js').then((m) => { m.stepDown({ force: true }); })")
    page.wait_for_timeout(200)
    r = page.evaluate(ROOT)
    assert r["deg"] == "3" and r["tr"] == "reduced", "step 3: no blur"
    assert page.evaluate(STATUS)["still"], "and the light holds still"
    page.evaluate("location.hash = '#/settings?section=motion'")
    page.wait_for_timeout(900)
    page.get_by_role("button", name="Turn effects back on").first.click()
    page.wait_for_timeout(300)
    assert page.evaluate(ROOT)["deg"] == "0" and page.evaluate(ROOT)["tr"] == "full"
    page.close()
    assert problems == []


def test_auto_degrade_off_or_a_running_game_never_steps_down(browser, base):
    page, problems = open_page(browser, base, "&autodegrade=0")
    page.wait_for_timeout(1600)
    page.evaluate(BURN)
    assert page.evaluate(ROOT)["deg"] == "0"
    page.close()
    page, problems2 = open_page(browser, base)
    page.evaluate("import('./js/store.js').then(({ store }) => store.set({ games: { x: { instance_id: 'x', state: 'running' } } }))")
    page.wait_for_timeout(1600)
    page.evaluate(BURN)
    assert page.evaluate(ROOT)["deg"] == "0"
    page.close()
    assert problems == [] and problems2 == []


def test_pointer_effects_stay_within_limits_and_let_go(browser, base):
    page, problems = open_page(browser, base, route="#/design?tab=alive")
    card = page.locator(".gx-tilt").bounding_box()
    page.mouse.move(card["x"] + card["width"] * 0.9, card["y"] + card["height"] * 0.12)
    page.wait_for_timeout(500)
    tf = page.evaluate("document.querySelector('.gx-tilt').style.transform")
    angles = [abs(float(a)) for a in __import__("re").findall(r"rotate[XY]\((-?[\d.]+)deg\)", tf)]
    assert angles and max(angles) <= 4.01
    btn = page.locator(".gx-alive-row .btn-primary").bounding_box()
    page.mouse.move(btn["x"] + btn["width"] - 4, btn["y"] + 4)
    page.wait_for_timeout(600)
    dx, dy = page.evaluate("document.querySelector('.gx-alive-row .btn-primary').style.translate.split(' ').map(parseFloat)")
    assert 0 < (dx * dx + dy * dy) ** 0.5 <= 4.01
    assert page.locator(".gx-alive-row .btn-primary > .btn-sheen").count() == 1
    page.mouse.move(5, 790)
    page.wait_for_timeout(900)
    assert page.evaluate("[document.querySelector('.gx-tilt').style.transform, document.querySelector('.gx-alive-row .btn-primary').style.translate]") == ["", ""]
    page.close()
    assert problems == []


def test_settings_section_and_gallery_tab(browser, base):
    page, problems = open_page(browser, base, route="#/settings?section=motion")
    text = page.inner_text("#view")
    for label in ("Motion and effects", "Ambient light", "Cursor spotlight", "Turn effects down when things get slow", "Interface sounds"):
        assert label in text, label
    page.locator("[data-key='ambient_particles-snow']").first.check(force=True)
    page.wait_for_timeout(300)
    assert page.evaluate(STATUS)["flags"]["particles"] == "snow"
    page.evaluate("location.hash = '#/design?tab=alive'")
    page.wait_for_timeout(900)
    assert "Ambient canvas and auto-degrade" in page.inner_text("#view")
    assert "fps" in page.inner_text(".kv") or "Measuring" in page.inner_text(".kv")
    page.close()
    assert problems == []
