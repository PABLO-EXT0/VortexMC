"""P5 in headless Chromium (mock backend): the centered hero, tracking, panorama, custom skin, launch morph, responsive Home."""
import json
import struct
import subprocess
import zlib

import pytest

from vortexmc.core.paths import ui_dir
from vortexmc.core.uiserver import UIServer

playwright = pytest.importorskip("playwright.sync_api")
Q = "seed=1&backdrop=scene&time=dusk"


@pytest.fixture(scope="module")
def browser():
    with playwright.sync_playwright() as p:
        try:
            b = p.chromium.launch()
        except Exception as e:  # noqa: BLE001
            pytest.skip(f"chromium unavailable: {e}")
        yield b
        b.close()


@pytest.fixture(scope="module")
def base():
    server = UIServer(ui_dir())
    yield server.start()
    server.stop()


def open_home(browser, base, query=Q, width=1400, height=900, csp=False):
    page = browser.new_page(bypass_csp=not csp, viewport={"width": width, "height": height})
    problems = []
    page.on("console", lambda m: problems.append(m.text) if m.type == "error" else None)
    page.on("pageerror", lambda e: problems.append(str(e)))
    page.goto(f"{base}/?mock=1&{query}")
    page.wait_for_selector(".page", timeout=8000)
    page.wait_for_timeout(600)
    return page, problems


def png_file(tmp_path, name, w, h):
    head = struct.pack(">IIBBBBB", w, h, 8, 6, 0, 0, 0)
    raw = zlib.compress((b"\x00" + b"\x80\x40\x20\xff" * w) * h)
    chunk = lambda k, d: struct.pack(">I", len(d)) + k + d + struct.pack(">I", zlib.crc32(k + d))
    path = tmp_path / name
    path.write_bytes(b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", head) + chunk(b"IDAT", raw) + chunk(b"IEND", b""))
    return path


@pytest.mark.parametrize("width", (900, 1100, 1400))
def test_character_and_launch_share_the_hero_center(browser, base, width):
    page, problems = open_home(browser, base, width=width)
    c = page.evaluate("""(()=>{const m=(s)=>{const r=document.querySelector(s).getBoundingClientRect();return {c:r.left+r.width/2,t:r.top,b:r.bottom,h:r.height}};
      return {hero:m('.scene'),fig:m('.scene-figure'),launch:m('.launch'),tag:m('.scene-tag'),over:document.getElementById('view').scrollWidth-document.getElementById('view').clientWidth}})()""")
    assert abs(c["fig"]["c"] - c["hero"]["c"]) < 2 and abs(c["launch"]["c"] - c["hero"]["c"]) < 2
    assert c["launch"]["t"] >= c["fig"]["b"] - 1                       # Launch sits directly beneath the character
    assert c["launch"]["t"] - c["fig"]["b"] < 40
    assert 0.5 < (c["fig"]["b"] - c["hero"]["t"]) / c["hero"]["h"] < 0.8   # feet around the lower third
    assert c["tag"]["t"] >= c["fig"]["t"] and c["over"] <= 0
    page.close()
    assert problems == []


def test_side_column_moves_under_the_hero_and_then_stacks(browser, base):
    for width, under, columns in ((1400, False, 1), (1100, True, 2), (900, True, 1)):
        page, _ = open_home(browser, base, width=width)
        side = page.evaluate("""(()=>{const s=document.querySelector('.home-side').getBoundingClientRect(),h=document.querySelector('.scene').getBoundingClientRect();
          return {below:s.top>=h.bottom,columns:getComputedStyle(document.querySelector('.home-side')).gridTemplateColumns.split(' ').length}})()""")
        assert side["below"] is under
        if under:
            assert side["columns"] == columns
        page.close()


def test_real_csp_allows_the_panorama_and_the_figure(browser, base):
    page, problems = open_home(browser, base, csp=True)
    page.wait_for_selector(".pano.is-in .pano-near", timeout=5000)
    assert page.evaluate("getComputedStyle(document.querySelector('.pano-near')).backgroundImage").startswith('url("blob:')
    page.close()
    assert problems == []


def test_panorama_rotates_on_the_compositor_and_holds_still_when_reduced(browser, base):
    page, _ = open_home(browser, base)
    page.wait_for_selector(".pano.is-in .pano-near")
    state = page.evaluate("document.querySelector('.pano-near').getAnimations().map(a=>[a.playState,a.effect.getKeyframes()[1].transform])")
    assert state and state[0][0] == "running" and "translate" in state[0][1]
    assert page.locator(".pano-far").count() == 1 and page.locator(".pano-mid").count() == 1
    page.close()
    page, _ = open_home(browser, base, Q + "&motion=reduced")
    page.wait_for_selector(".pano.is-in .pano-near")
    assert page.evaluate("document.querySelector('.pano-near').getAnimations().length") == 0
    page.close()


def test_head_turns_for_a_cursor_anywhere_and_eases_back(browser, base):
    page, problems = open_home(browser, base)
    page.wait_for_selector(".scene-stage[data-render=model]", timeout=8000)
    shot = lambda: page.locator(".scene-figure").screenshot()
    page.mouse.move(5, 5)
    page.wait_for_timeout(900)
    left = shot()
    page.mouse.move(1395, 895)
    page.wait_for_timeout(900)
    right = shot()
    assert left != right
    page.evaluate("document.dispatchEvent(new PointerEvent('pointerout',{relatedTarget:null,bubbles:true}))")
    page.wait_for_timeout(1000)
    assert shot() != right
    page.close()
    assert problems == []


def test_click_waves_and_double_click_poses_without_errors(browser, base):
    page, problems = open_home(browser, base)
    page.wait_for_selector(".scene-stage[data-render=model]", timeout=8000)
    box = page.locator(".scene-figure").bounding_box()
    x, y = box["x"] + box["width"] / 2, box["y"] + box["height"] / 2
    page.mouse.move(x, y)
    page.wait_for_timeout(700)
    still = page.locator(".scene-figure").screenshot()
    page.mouse.click(x, y)
    page.wait_for_timeout(800)
    assert page.locator(".scene-figure").screenshot() != still
    page.mouse.dblclick(x, y)
    page.wait_for_timeout(300)
    page.close()
    assert problems == []


def test_launch_morphs_with_real_step_text_and_the_menu_uses_the_engine(browser, base):
    page, problems = open_home(browser, base, Q + "&slow=1")
    page.locator(".launch-pick").click()
    page.wait_for_selector(".launch-menu .menu-item")
    text = page.inner_text(".launch-menu")
    assert "Launch profile" in text and "Safe mode" in text and "Plain Survival" in text
    page.keyboard.press("Escape")
    page.wait_for_selector(".launch-menu", state="detached")
    page.locator(".scene .launch-main").click()
    try:
        page.get_by_role("button", name="Launch anyway").click(timeout=1500)
    except playwright.TimeoutError:
        pass
    page.wait_for_function("document.querySelector('.launch').dataset.phase === 'preparing'", timeout=4000)
    page.wait_for_function("/Checking game files|Preparing Java|Building/.test(document.querySelector('.launch-step').textContent)", timeout=4000)
    assert page.evaluate("getComputedStyle(document.querySelector('.launch-morph')).opacity") != "0"
    page.wait_for_function("document.querySelector('.scene').dataset.phase === 'running'", timeout=9000)
    assert page.locator(".run-panel .run-time").count() == 1 and page.locator(".run-panel").get_by_text("Show console").count() == 1
    page.close()
    assert problems == []


def test_custom_skin_previews_first_then_shows_on_home(browser, base, tmp_path):
    page, problems = open_home(browser, base, "seed=1#/settings?section=home")
    page.wait_for_selector("text=Skin on Home", timeout=6000)
    page.get_by_text("Custom PNG", exact=True).click()
    page.wait_for_selector("text=Choose a skin PNG")
    zone = page.locator(".dropzone", has_text="Choose a skin PNG").locator("input[type=file]")
    zone.set_input_files(str(png_file(tmp_path, "wrong.png", 50, 50)))
    page.wait_for_selector("text=64x64 or 64x32 pixels; this one is 50x50")
    page.locator(".dropzone", has_text="Choose a skin PNG").locator("input[type=file]").set_input_files(str(png_file(tmp_path, "good.png", 64, 64)))
    page.wait_for_selector("text=This is a preview")
    assert page.evaluate("(()=>window.__vxTheme!==undefined)()")
    page.get_by_role("button", name="Apply", exact=True).click()
    page.wait_for_selector("text=Reset skin")
    page.evaluate("location.hash='#/'")
    page.wait_for_selector(".scene-stage[data-skin=custom]", timeout=6000)
    page.close()
    assert [p for p in problems if "ERR_" not in p] == []


def test_flat_image_mode_leans_toward_the_cursor(browser, base, tmp_path):
    page, problems = open_home(browser, base, "seed=1#/settings?section=home")
    page.wait_for_selector("text=Skin on Home", timeout=6000)
    page.get_by_text("Flat image", exact=True).click()
    page.locator(".dropzone", has_text="Choose a PNG cutout").locator("input[type=file]").set_input_files(str(png_file(tmp_path, "cut.png", 200, 300)))
    page.get_by_role("button", name="Apply", exact=True).click()
    page.wait_for_function("document.querySelector('.skin-source-flat')?.src.startsWith('data:')", timeout=4000)
    page.evaluate("location.hash='#/'")
    page.wait_for_selector(".scene-cutout", timeout=6000)
    page.mouse.move(5, 5)
    page.wait_for_timeout(700)
    assert "rotate" in page.get_attribute(".scene-cutout", "style")
    page.close()
    assert problems == []


def test_panorama_library_add_use_remove(browser, base, tmp_path):
    page, problems = open_home(browser, base, "seed=1#/settings?section=home")
    page.wait_for_selector("text=Add a panorama", timeout=6000)
    page.locator(".dropzone", has_text="Add a panorama").locator("input[type=file]").set_input_files(str(png_file(tmp_path, "valley.png", 400, 200)))
    page.wait_for_selector(".pano-tile", timeout=4000)
    assert page.get_attribute(".pano-tile", "data-on") == "true"
    page.evaluate("location.hash='#/'")
    page.wait_for_selector(".pano[data-kind=strip].is-in", timeout=6000)
    page.evaluate("location.hash='#/settings?section=home'")
    page.get_by_role("button", name="Remove valley").click(timeout=5000)
    page.wait_for_selector(".pano-tile", state="detached")
    page.close()
    assert problems == []


def test_empty_hero_offers_the_first_instance_and_no_account_gets_our_own_skin(browser, base):
    page, problems = open_home(browser, base, "backdrop=scene")
    assert page.locator(".scene .scene-first").count() == 1 and page.locator(".launch").count() == 0
    assert page.get_attribute(".scene-stage", "data-skin") in (None, "default")
    assert page.locator(".home-account").get_by_text("Add a profile").count() == 1
    page.close()
    assert problems == []


def test_splash_is_skipped_on_reduced_motion(browser, base):
    page, _ = open_home(browser, base, "seed=1&splash=1&motion=reduced")
    assert page.evaluate("window.__vxMarks.splash") is False
    page.close()


LOGIC = """
import { MAX_PITCH, MAX_YAW, lookSettled, lookTarget, newLook, stepLook } from './js/hero/look.js';
import { waveEnvelope } from './js/hero/gestures.js';
const win = { width: 1400, height: 900 };
const rect = { left: 500, top: 200, width: 300, height: 500 };
const far = lookTarget(1400, 300, rect, win);
const near = lookTarget(680, 300, rect, win);
const s = newLook(); s.tyaw = 1; s.tpitch = 0.3;
let peak = 0; let bodyAtFifth = 0;
for (let i = 0; i < 180; i++) { stepLook(s, 1 / 60); peak = Math.max(peak, s.yaw.x); if (i === 11) bodyAtFifth = s.body.x / 0.32; }
console.log(JSON.stringify({ far: far.yaw, near: near.yaw, MAX_YAW, MAX_PITCH, top: lookTarget(0, 0, rect, win), peak, head: s.yaw.x, settled: lookSettled(s), bodyAtFifth, wave: [waveEnvelope(0), waveEnvelope(0.5), waveEnvelope(1)] }));
"""


def test_look_springs_are_critically_damped_and_the_body_lags(tmp_path):
    script = tmp_path / "logic.mjs"
    script.write_text(LOGIC.replace("./js/", (ui_dir() / "js").as_uri() + "/"), encoding="utf-8")
    try:
        out = json.loads(subprocess.run(["node", str(script)], capture_output=True, text=True, check=True).stdout)
    except FileNotFoundError:
        pytest.skip("node not installed")
    assert abs(out["far"] - out["MAX_YAW"]) < 0.01 and 0 < out["near"] < out["far"]
    assert abs(out["MAX_YAW"] - 1.22) < 0.02 and abs(out["MAX_PITCH"] - 0.61) < 0.02
    assert out["top"]["yaw"] < 0 and out["top"]["pitch"] < 0
    assert out["peak"] <= 1.0005 and abs(out["head"] - 1) < 0.01 and out["settled"]    # never overshoots
    assert out["bodyAtFifth"] < 0.6
    assert out["wave"] == [0, 1, 0]


