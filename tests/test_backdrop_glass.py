"""The static backdrop and the glass surfaces: contrast floors (node), old settings still loading, and the page itself
in headless Chromium (one fixed backdrop, nothing animating behind the app, glass on every surface of a translucent look,
solid everywhere a look or a setting asks for it)."""
import json
import re
import shutil
import subprocess

import pytest

from vortexmc.core.appearance_schema import PRESET_RULES, RETIRED, THEME_RULES, check_values
from vortexmc.core.config import ConfigStore
from vortexmc.core.config_migrate import CONFIG_VERSION, migrate
from vortexmc.core.paths import ui_dir
from vortexmc.core.uiserver import UIServer

UI = ui_dir()
OLD_UI = {"theme": "glass-dark", "backdrop": "panorama", "pano_id": "p1", "pano_time": "night", "pano_blur": 4, "pano_parallax": 50,
          "panoramas": [{"id": "p1", "name": "Old", "kind": "image", "files": ["a.png"], "thumb": "b.png"}],
          "ambient": True, "ambient_particles": "snow", "ambient_spotlight": False, "hero_particles": False, "hero_parallax": True,
          "hero_cycle": True, "hero_tint": True, "hero_accent_app": True, "auto_degrade": False, "degrade": 2}


# --- old settings -----------------------------------------------------------------------------------------------------

def test_an_old_config_with_panorama_and_ambient_keys_loads_and_keeps_its_records(tmp_path):
    theme = {"id": "mine", "name": "Mine", "values": {"theme": "glass-dark", "accent": "#7c8cff", "backdrop": "scene"}}
    preset = {"id": "night", "name": "Night", "values": {"theme": "dark", "theme_id": "dark", "pano_time": "night", "ambient_particles": "dust", "hero": True}}
    path = tmp_path / "config.json"
    path.write_text(json.dumps({"version": 6, "ui": {**OLD_UI, "themes": [theme], "presets": [preset], "theme_id": "mine"}}), encoding="utf-8")
    store = ConfigStore(path)
    store.load()
    ui = store.get()["ui"]
    assert not any(k in ui for k in RETIRED)
    assert ui["themes"][0]["values"] == {"theme": "glass-dark", "accent": "#7c8cff"}        # the saved theme survived, minus the old key
    assert ui["presets"][0]["values"] == {"theme": "dark", "theme_id": "dark", "hero": True}
    assert ui["theme"] == "glass-dark" and ui["theme_id"] == "mine"
    assert not [w for w in store.warnings if "themes" in w or "presets" in w]
    store.update({"ui": {"accent": "#c58bff"}})                                              # and it saves as the new version
    assert json.loads(path.read_text(encoding="utf-8"))["version"] == CONFIG_VERSION == 7


def test_migration_drops_only_retired_keys_and_leaves_odd_shapes_to_the_schema():
    raw = {"version": 6, "ui": {**OLD_UI, "accent": "#ffffff", "themes": ["not a record", {"id": "x", "values": "odd"}]}}
    out = migrate(raw)
    assert out["version"] == 7 and out["ui"]["accent"] == "#ffffff" and not any(k in out["ui"] for k in RETIRED)
    assert out["ui"]["themes"] == ["not a record", {"id": "x", "values": "odd"}]
    assert migrate({"version": 7, "ui": {}}) == {"version": 7, "ui": {}}


def test_an_exported_preset_from_an_older_version_still_imports():
    assert check_values({"theme": "dark", "pano_scrim": 50, "ambient": True}, PRESET_RULES) == {"theme": "dark"}
    assert check_values({"theme": "dark", "backdrop": "auto"}, THEME_RULES) == {"theme": "dark"}
    with pytest.raises(ValueError):
        check_values({"theme": "dark", "something_new": 1}, THEME_RULES)                    # unknown, not retired: still refused
    assert not RETIRED & set(PRESET_RULES)


# --- contrast floors (color_core.js in node) ---------------------------------------------------------------------------

needs_node = pytest.mark.skipif(shutil.which("node") is None, reason="node not installed")


def run_core(body: str):
    script = f"globalThis.window = globalThis; require({json.dumps(str(UI / 'js' / 'color_core.js'))}); const C = globalThis.__vxColor;\n{body}"
    res = subprocess.run(["node", "-e", script], capture_output=True, text=True)
    assert res.returncode == 0, res.stderr
    return json.loads(res.stdout.strip().splitlines()[-1])


@needs_node
def test_text_stays_at_4_5_to_1_on_every_glass_level_and_tint_in_every_theme():
    fails = run_core("""
      const fails = [];
      const themes = ['dark', 'light', 'amoled', 'glass-dark', 'glass-light'];
      const pictures = [null, [], ['#ffffff', '#ffffff'], ['#000000', '#000000'], ['#f2e14a', '#3a2b10'], ['#87cefa', '#0b1d3a']];
      for (const theme of themes) for (const surface_style of ['glass', 'frosted']) for (const glass_intensity of [0, 50, 100])
      for (const glass_opacity of [-1, 50]) for (const tint_strength of [0, 80]) for (const accent of ['#f7a830', '#ffffff', '#4fd0d8']) for (const pic of pictures) {
        const ui = { theme, surface_style, glass_intensity, glass_opacity, tint_strength, tint_hue: 300, accent };
        const g = C.glassLook(ui, pic); const pal = C.palette(ui);
        const backs = (pic === null ? null : pic.length ? pic : ['#ffffff', '#000000']);
        const v = C.cssVars(ui, null);
        const gradient = theme === 'amoled' ? [pal.bg] : [v['--backdrop-a'], v['--backdrop-b'], v['--backdrop-c'], pal.bg];   // AMOLED: plain black
        const worst = (backs ?? gradient)
          .map((x) => C.over(pal.bg, x, g.scrim));
        for (const b of worst) {
          for (const k of ['text-1', 'text-2']) if (C.ratio(pal[k], b) < 4.5) fails.push([theme, 'backdrop', k, pic]);
          for (const a of [g.a1, g.a2, g.a3]) {
            const glass = C.over(pal['surface-1'], b, a);
            for (const k of ['text-1', 'text-2', 'text-3']) if (C.ratio(pal[k], glass) < 4.5) fails.push([theme, surface_style, glass_intensity, glass_opacity, a, k, pic]);
          }
        }
      }
      console.log(JSON.stringify(fails.slice(0, 10)));""")
    assert fails == []


@needs_node
def test_high_contrast_is_always_solid_and_blur_levels_map_to_pixels():
    out = run_core("""console.log(JSON.stringify([
      C.surfaceOf({ theme: 'high-contrast', surface_style: 'glass' }), C.surfaceOf({ theme: 'dark' }), C.surfaceOf({ theme: 'glass-light' }),
      C.BLUR_LEVELS, C.glassLook({ theme: 'glass-dark', glass_blur: -1 }).blur, C.glassLook({ theme: 'glass-dark', glass_blur: 24 }).blur,
      C.glassLook({ theme: 'glass-dark', surface_style: 'frosted', glass_blur: 20 }).blur,
      C.glassLook({ theme: 'glass-dark', glass_intensity: 100 }).a1 < C.glassLook({ theme: 'glass-dark', glass_intensity: 0 }).a1]))""")
    assert out[:3] == ["solid", "solid", "glass"]
    assert out[3] == {"low": 12, "medium": 18, "high": 24} and out[4] == 18 and out[5] == 24 and out[6] == 12
    assert out[7] is True                                                        # higher intensity = clearer glass


# --- the page ----------------------------------------------------------------------------------------------------------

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


def page_at(browser, base, query, route="#/"):
    ctx = browser.new_context(viewport={"width": 1280, "height": 860})
    page = ctx.new_page()
    problems = []
    page.on("console", lambda m: problems.append(m.text) if m.type == "error" else None)
    page.on("pageerror", lambda e: problems.append(str(e)))
    page.goto(f"{base}/?mock=1&seed=1&skin=0&{query}{route}")
    page.wait_for_selector(".page", timeout=10000)
    page.wait_for_timeout(800)
    return page, problems


BLUR = "(sel) => [...document.querySelectorAll(sel)].map((e) => getComputedStyle(e).backdropFilter)"


def test_one_static_backdrop_and_nothing_animates_behind_the_app(browser, base):
    page, problems = page_at(browser, base, "theme=glass-dark")
    info = page.evaluate("""(() => {
      const b = getComputedStyle(document.body, '::before'), a = getComputedStyle(document.body, '::after');
      return { pos: b.position, img: b.backgroundImage, scrim: Number(a.opacity), canvases: document.querySelectorAll('.scene canvas, .ambient canvas').length,
        anims: document.getAnimations().filter((x) => x.playState === 'running' && x.effect?.getComputedTiming().iterations === Infinity).length,
        pano: document.querySelectorAll('.pano, .scene-clip, .ambient').length };
    })()""")
    assert info["pos"] == "fixed" and "radial-gradient" in info["img"]
    assert 0 < info["scrim"] < 0.5                                      # the built-in gradient needs only a light scrim
    assert info["canvases"] == 0 and info["pano"] == 0 and info["anims"] == 0
    # The hero holds the walking figure (a repaint every frame), so it never blurs: a blur would re-run every frame.
    assert page.evaluate("getComputedStyle(document.querySelector('.scene')).backdropFilter") == "none"
    frames = page.evaluate("""new Promise((r) => { let n = 0; const raf = window.requestAnimationFrame;
      window.requestAnimationFrame = (f) => { n++; return raf(f); }; setTimeout(() => r(n), 1500); })""")
    assert frames <= 2, "something keeps a frame loop running with the figure off"
    page.context.close()
    assert problems == []


@pytest.mark.parametrize("route", ["#/", "#/discover", "#/instances", "#/settings?section=appearance"])
def test_a_glass_look_puts_every_panel_on_glass(browser, base, route):
    page, problems = page_at(browser, base, "theme=glass-dark", route)
    assert page.evaluate("document.documentElement.dataset.glass") == "on"
    blurs = page.evaluate(f"({BLUR})('.sidebar, .topbar, .page .card:not(.content-card):not(.instance-card):not(.card-interactive)')")
    top = page.evaluate("""[...document.querySelectorAll('.page .card')].filter((c) => !c.parentElement.closest('.card, .scene, .dialog'))
      .filter((c) => !c.matches('.content-card, .instance-card, .card-interactive, .pack-card, .modpack-card, .channel-card, .sk-card')).length""")
    assert len(blurs) >= 2 and sum("blur(" in b for b in blurs) >= 2 + min(1, top)
    nested = page.evaluate(f"({BLUR})('.card .card, .scene .card')")
    assert all(b == "none" for b in nested), "glass inside glass"
    rows = page.evaluate(f"({BLUR})('.content-card, .instance-card')")
    assert all(b == "none" for b in rows), "a blur per list item"
    page.context.close()
    assert problems == []


def test_menus_dialogs_and_toasts_are_glass_too(browser, base):
    page, problems = page_at(browser, base, "theme=glass-light")
    page.keyboard.press("Control+k")
    page.wait_for_selector(".dialog.palette[open]", timeout=4000)
    assert "blur(" in page.evaluate("getComputedStyle(document.querySelector('.dialog.palette')).backdropFilter")
    page.keyboard.press("Escape")
    page.wait_for_timeout(400)
    page.locator(".launch-pick").first.click()
    page.wait_for_selector(".menu", timeout=4000)
    menu = page.evaluate("(() => { const s = getComputedStyle(document.querySelector('.menu')); return [s.backdropFilter, s.backgroundImage]; })()")
    assert "blur(" in menu[0] and "gradient" in menu[1]
    page.context.close()
    assert problems == []


@pytest.mark.parametrize("query", ["theme=high-contrast&surface=glass", "theme=dark", "theme=glass-dark&transparency=reduced", "theme=glass-dark&lite=1"])
def test_solid_looks_and_settings_stay_solid(browser, base, query):
    page, problems = page_at(browser, base, query, "#/instances")
    assert page.evaluate("document.documentElement.dataset.glass") == "off"
    blurs = page.evaluate(f"({BLUR})('.sidebar, .topbar, .card, .menu, .dialog, .toast')")
    assert blurs and all(b == "none" for b in blurs)
    if "high-contrast" in query:
        assert page.evaluate("Number(getComputedStyle(document.body, '::after').opacity)") == 0
    page.context.close()
    assert problems == []


def test_glass_css_has_a_near_solid_fallback_and_never_animates_the_blur():
    css = (UI / "css" / "glass.css").read_text(encoding="utf-8")
    assert "@supports not ((backdrop-filter: blur(1px)) or (-webkit-backdrop-filter: blur(1px)))" in css
    for f in (UI / "css").rglob("*.css"):
        text = f.read_text(encoding="utf-8")
        assert not re.search(r"transition(-property)?\s*:[^;}]*backdrop", text), f.name
        assert "mix-blend-mode:" not in text, f.name
