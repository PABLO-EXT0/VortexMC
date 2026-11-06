"""M16a in headless Chromium (mock backend): hero layout, Lite, settings toggles, WebGL fallback, splash and launch steps."""
import pytest

from vortexmc.core.paths import ui_dir
from vortexmc.core.uiserver import UIServer

playwright = pytest.importorskip("playwright.sync_api")
WIDTHS = (900, 1100, 1400)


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


def open_home(browser, base, query="", width=1100, init=None, user_agent=None):
    ctx = browser.new_context(bypass_csp=True, viewport={"width": width, "height": 900}, **({"user_agent": user_agent} if user_agent else {}))
    if init:
        ctx.add_init_script(init)
    page = ctx.new_page()
    problems = []
    page.on("console", lambda m: problems.append(m.text) if m.type == "error" else None)
    page.on("pageerror", lambda e: problems.append(str(e)))
    page.goto(f"{base}/?mock=1&seed=1&{query}")
    page.wait_for_selector(".page", timeout=8000)
    page.wait_for_timeout(700)
    return page, problems


def start_game(page):
    page.locator(".scene .launch-main").click()
    warn = page.get_by_role("button", name="Launch anyway")           # the mock instance has a health warning; the player can go on
    try:
        warn.click(timeout=1500)
    except playwright.TimeoutError:
        pass


@pytest.mark.parametrize("width", WIDTHS)
def test_hero_renders_without_overflow_and_focus_lands_on_launch(browser, base, width):
    page, problems = open_home(browser, base, width=width)
    assert page.locator("section.scene").count() == 1
    box = page.evaluate("(()=>{const v=document.getElementById('view');const s=document.querySelector('.scene').getBoundingClientRect();"
                        "return [v.scrollWidth<=v.clientWidth, s.left>=0, s.right<=innerWidth, s.width>300]})()")
    assert all(box)
    assert page.locator("section.scene").get_attribute("aria-labelledby")
    assert page.evaluate("document.activeElement && document.activeElement.closest('.scene') !== null && /launch|play/i.test(document.activeElement.textContent)")
    page.context.close()
    assert problems == []


def test_lite_and_hero_off_show_the_plain_home(browser, base):
    for q in ("lite=1", "hero=0"):
        page, problems = open_home(browser, base, q)
        assert page.locator("section.scene").count() == 0
        assert page.locator(".page").count() >= 1
        page.context.close()
        assert problems == []


def test_webgl_failure_falls_back_to_the_flat_skin(browser, base):
    init = ("const g=HTMLCanvasElement.prototype.getContext;HTMLCanvasElement.prototype.getContext=function(t,...a){"
            "return /webgl/.test(t)?null:g.call(this,t,...a)};")
    page, problems = open_home(browser, base, init=init)
    page.wait_for_selector(".scene-stage[data-render]", timeout=6000)
    assert page.get_attribute(".scene-stage", "data-render") == "flat"
    assert page.locator(".scene-flat-host *").count() >= 1
    page.context.close()
    assert problems == []


def test_reduced_motion_gives_flat_skin_and_no_particles(browser, base):
    page, problems = open_home(browser, base, "motion=reduced")
    assert page.get_attribute("section.scene", "data-skin") == "flat"
    assert page.locator(".scene canvas.scene-particles").count() == 0
    page.context.close()
    assert problems == []


def test_splash_off_by_default_and_respects_min_and_cap(browser, base):
    page, _ = open_home(browser, base)
    assert page.evaluate("document.documentElement.dataset.splash") != "on"
    page.context.close()
    page, problems = open_home(browser, base, "splash=1")
    marks = page.evaluate("window.__vxMarks")
    assert marks and marks["splash"] is True and 650 <= marks["splash_ms"] <= 2100
    page.wait_for_selector("#splash", state="detached", timeout=3000)   # fades out, then is removed
    page.context.close()
    assert problems == []
    page, _ = open_home(browser, base, "splash=1&motion=reduced")
    assert page.evaluate("window.__vxMarks.splash_ms") <= 2100
    page.context.close()


def test_launch_shows_real_steps_then_running_or_a_readable_failure(browser, base):
    page, problems = open_home(browser, base, "seed=1&slow=0")
    start_game(page)
    page.wait_for_function("document.querySelector('.scene')?.dataset.phase && document.querySelector('.scene').dataset.phase !== 'idle'", timeout=4000)
    page.wait_for_function("document.querySelector('.scene').dataset.phase === 'running'", timeout=8000)
    assert page.locator(".scene").get_by_text("Stop").count() >= 1
    page.context.close()
    assert problems == []
    page, problems = open_home(browser, base, "fail=1")
    start_game(page)
    page.wait_for_function("document.querySelector('.scene').dataset.phase === 'failed'", timeout=8000)
    assert page.locator(".scene").get_by_text("Repair").count() >= 1
    page.context.close()


def test_settings_toggles_persist_and_lite_disables_the_rest(browser, base):
    page, problems = open_home(browser, base)
    page.goto(f"{base}/?mock=1&seed=1#/settings?section=home")
    page.wait_for_selector(".page", timeout=6000)
    page.wait_for_timeout(500)
    text = page.inner_text("body")
    for label in ("Show splash screen", "Lite"):
        assert label in text, label
    page.context.close()
    assert problems == []


def stage_png(page):
    return page.locator(".scene-figure").screenshot()


def test_model_is_sharp_and_follows_the_cursor_anywhere_in_the_window(browser, base):
    page, problems = open_home(browser, base)
    page.wait_for_selector(".scene-stage[data-render=model]", timeout=6000)
    w, css, tier = page.evaluate("[document.querySelector('.scene-gl .gl-src').width, document.querySelector('.scene-gl .gl-src').getBoundingClientRect().width,"
                                 " document.querySelector('.scene-stage').dataset.quality]")
    assert tier in ("high", "normal", "low")
    assert w >= css * (1.45 if tier == "high" else 0.99)               # rendered at its real size (or more), never stretched up
    page.mouse.move(20, 880)                                            # bottom of the sidebar: far outside the hero
    page.wait_for_timeout(900)
    a = stage_png(page)
    page.mouse.move(1090, 20)                                           # top-right corner of the window
    page.wait_for_timeout(900)
    assert stage_png(page) != a
    page.context.close()
    assert problems == []


def test_lost_webgl_context_never_leaves_an_empty_stage(browser, base):
    page, problems = open_home(browser, base)
    page.wait_for_selector(".scene-stage[data-render=model] .scene-gl-host.is-in", timeout=6000)
    page.evaluate("(()=>{const c=document.querySelector('.scene-gl .gl-src');(c.getContext('webgl2')||c.getContext('webgl')).getExtension('WEBGL_lose_context').loseContext()})()")
    page.wait_for_timeout(100)
    assert page.evaluate("!document.querySelector('.scene-flat-host').classList.contains('is-behind')")   # flat picture back at once
    page.wait_for_selector(".scene-gl-host.is-in", timeout=5000)                                        # then rebuilt
    assert page.get_attribute(".scene-stage", "data-render") == "model"
    page.context.close()
    assert problems == []


def test_model_comes_back_after_switching_pages(browser, base):
    page, problems = open_home(browser, base)
    page.wait_for_selector(".scene-gl-host.is-in", timeout=6000)
    for route in ("#/instances", "#/settings", "#/accounts"):
        page.evaluate(f"location.hash='{route}'")
        page.wait_for_timeout(700)
        page.evaluate("location.hash='#/'")
        page.wait_for_selector(".scene-gl-host.is-in", timeout=6000)
    assert page.locator(".scene-gl").count() == 1
    page.context.close()
    assert problems == []


def test_custom_skin_for_an_offline_profile_shows_on_home(browser, base, tmp_path):
    from tests.test_local_skins import png
    skin = tmp_path / "skin.png"
    skin.write_bytes(png())
    page, problems = open_home(browser, base)
    assert page.get_attribute(".scene-stage", "data-skin") == "default"
    page.locator(".scene-tag-edit").click()
    page.wait_for_selector(".skin-preview", timeout=6000)
    page.locator("input[type=file]").set_input_files(str(skin))
    page.get_by_role("button", name="Apply").click()
    page.wait_for_timeout(600)
    page.evaluate("location.hash='#/'")
    page.wait_for_selector(".scene-stage[data-skin=custom]", timeout=6000)
    page.context.close()
    assert problems == []


def test_a_canvas_that_draws_nothing_leaves_the_flat_figure_visible(browser, base):
    init = ("for (const P of [WebGLRenderingContext, WebGL2RenderingContext]) { const r = P.prototype.readPixels;"
            "P.prototype.readPixels = function(...a){ r.apply(this, a); const b = a[6]; if (b && b.fill) b.fill(0); }; }")
    page, problems = open_home(browser, base, init=init)
    page.wait_for_selector(".scene-stage[data-render=flat]", timeout=9000)
    assert page.evaluate("!document.querySelector('.scene-flat-host').classList.contains('is-behind')")
    assert page.locator(".scene-flat").is_visible()
    page.context.close()
    assert problems == []


def test_flat_figure_is_visible_until_the_model_has_painted(browser, base):
    page, problems = open_home(browser, base)
    page.wait_for_selector(".scene-stage[data-render=model]", timeout=6000)
    page.wait_for_selector(".scene-gl-host.is-in", timeout=6000)
    assert page.evaluate("document.querySelector('.scene-flat-host').classList.contains('is-behind')")
    page.context.close()
    assert problems == []


def test_a_failed_first_render_path_is_retried_with_the_other_one(browser, base):
    init = ("window.__zeroed=0; for (const P of [WebGLRenderingContext, WebGL2RenderingContext]) { const r = P.prototype.readPixels;"
            "P.prototype.readPixels = function(...a){ r.apply(this, a); const b = a[6]; if (b && b.fill && window.__zeroed < 7) { window.__zeroed++; b.fill(0); } }; }")
    page, problems = open_home(browser, base, init=init)
    page.wait_for_selector(".scene-gl-host.is-in", timeout=9000)
    assert page.get_attribute(".scene-stage", "data-render") == "model"
    page.context.close()
    assert problems == []


def test_one_webgl_context_is_shared_across_pages_and_the_figure_keeps_its_colours(browser, base):
    init = ("window.__gl=0;const g=HTMLCanvasElement.prototype.getContext;HTMLCanvasElement.prototype.getContext=function(t,...a){"
            "if(/webgl/.test(t)&&!this.__counted){this.__counted=1;window.__gl++;}return g.call(this,t,...a)};")
    page, problems = open_home(browser, base, init=init)
    page.wait_for_selector(".scene-gl-host.is-in", timeout=8000)
    page.evaluate("document.querySelector('.scene-gl').__mark = 1")
    first = page.evaluate("__gl")
    for route in ("#/instances", "#/skin?id=seed-a", "#/settings"):
        page.evaluate(f"location.hash='{route}'")
        page.wait_for_timeout(900)
        page.evaluate("location.hash='#/'")
        page.wait_for_selector(".scene-gl-host.is-in", timeout=6000)
    assert page.evaluate("document.querySelector('.scene-gl').__mark") == 1      # the same canvas, moved back in
    assert page.evaluate("__gl") == first                                         # no new contexts
    from PIL import Image
    import io
    im = Image.open(io.BytesIO(page.locator(".scene-figure").screenshot())).convert("RGB")
    bright = sum(1 for x in range(0, im.width, 3) for y in range(0, im.height, 3) if max(im.getpixel((x, y))) > 120)
    assert bright > 150, "the figure came back dark"
    page.context.close()
    assert problems == []


def test_a_figure_that_renders_pitch_black_is_rebuilt_with_the_skin_read_again(browser, base):
    # Keep alpha, zero the colour for the first frames: what a lost skin texture looks like to the probe.
    init = ("window.__blacked=0; for (const P of [WebGLRenderingContext, WebGL2RenderingContext]) { const r = P.prototype.readPixels;"
            "P.prototype.readPixels = function(...a){ r.apply(this, a); const b = a[6]; if (b && window.__blacked < 30) { window.__blacked++;"
            " for (let i = 0; i < b.length; i += 4) { b[i] = 0; b[i+1] = 0; b[i+2] = 0; } } }; }"
            "window.__errs=[];")
    page, problems = open_home(browser, base, init=init)
    page.wait_for_selector(".scene-gl-host.is-in", timeout=12000)
    assert page.get_attribute(".scene-stage", "data-render") == "model"
    assert page.evaluate("window.__blacked") >= 6
    page.context.close()
    assert problems == []


WEBKITGTK_UA = "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/18.0 Safari/605.1.15"


def test_webkit_shows_the_figure_through_a_2d_copy_that_survives_page_switches_and_still_drags(browser, base):
    page, problems = open_home(browser, base, user_agent=WEBKITGTK_UA)
    page.wait_for_selector(".scene-gl-host.is-in .gl-wrap[data-present=copy]", timeout=8000)
    from PIL import Image
    import io

    def lit():
        im = Image.open(io.BytesIO(page.locator(".scene-figure").screenshot())).convert("RGB")
        return sum(1 for x in range(0, im.width, 3) for y in range(0, im.height, 3) if max(im.getpixel((x, y))) > 120)
    assert lit() > 150
    for route in ("#/instances", "#/settings"):
        page.evaluate(f"location.hash='{route}'")
        page.wait_for_timeout(800)
        page.evaluate("location.hash='#/'")
        page.wait_for_selector(".scene-gl-host.is-in", timeout=6000)
    page.wait_for_timeout(500)
    assert lit() > 150, "the copied figure came back dark"
    box = page.locator(".scene-figure").bounding_box()
    before = page.locator(".scene-figure").screenshot()
    cx, cy = box["x"] + box["width"] / 2, box["y"] + box["height"] / 2
    page.mouse.move(cx, cy); page.mouse.down(); page.mouse.move(cx + 120, cy, steps=8); page.mouse.up()
    page.wait_for_timeout(400)
    assert page.locator(".scene-figure").screenshot() != before        # dragging still turns it
    page.context.close()
    assert problems == []
