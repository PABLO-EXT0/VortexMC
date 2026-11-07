"""App layouts (js/layouts.js, css/layouts/, pages/home/compose.js): the setting, first paint, readable colours for every
layout's look, and each layout in headless Chromium (shell, Home arrangement, picking one in Settings, no overflow)."""
import json
import re
import shutil
import subprocess

import pytest

from vortexmc.core.config import DEFAULTS, LAYOUTS, ConfigStore
from vortexmc.core.paths import ui_dir
from vortexmc.core.uiserver import UIServer
from vortexmc.main import boot_query

UI = ui_dir()
JS = UI / "js"


def test_layout_setting_defaults_validates_and_reaches_first_paint(tmp_path):
    assert DEFAULTS["ui"]["layout"] == "vortex" and LAYOUTS == ("vortex", "crit", "fastclient", "lunar")
    path = tmp_path / "config.json"
    path.write_text(json.dumps({"version": 7, "ui": {"layout": "netscape"}}))
    store = ConfigStore(path)
    store.load()
    assert store.get()["ui"]["layout"] == "vortex"
    assert "layout=" not in boot_query(DEFAULTS["ui"]) and "layout=lunar" in boot_query({**DEFAULTS["ui"], "layout": "lunar"})
    pre = (JS / "preboot.js").read_text(encoding="utf-8")
    assert "root.dataset.layout" in pre and "q.get('layout')" in pre
    ids = re.search(r"LAYOUT_IDS = \[([^\]]*)\]", (JS / "layouts.js").read_text(encoding="utf-8")).group(1)
    assert tuple(re.findall(r"'([a-z]+)'", ids)) == LAYOUTS


def top_level(selector_list):
    """Split a selector list on commas that are not inside :is() or :has()."""
    out, depth, cur = [], 0, ""
    for ch in selector_list:
        depth += ch == "("
        depth -= ch == ")"
        if ch == "," and depth == 0:
            out.append(cur.strip())
            cur = ""
        else:
            cur += ch
    return [x for x in [*out, cur.strip()] if x]


def test_layout_css_is_scoped_and_uses_tokens_only():
    for name in ("crit", "fastclient", "lunar"):
        css = (UI / "css" / "layouts" / f"{name}.css").read_text(encoding="utf-8")
        assert not re.search(r"#[0-9a-fA-F]{3,8}\b|rgba?\(", css), name
        for rule in re.findall(r"^([^{}/@\s][^{]*)\{", css, re.M):
            for sel in top_level(rule):
                assert f'[data-layout="{name}"]' in sel or sel.startswith(f".home-{name[:4]}") or sel.startswith(".home-crit"), (name, sel)
    html = (UI / "index.html").read_text(encoding="utf-8")
    assert all(f"css/layouts/{n}.css" in html for n in ("base", "crit", "fastclient", "lunar"))
    readme = (UI.parent.parent / "README.md").read_text(encoding="utf-8")
    assert "### App layouts" in readme and "not affiliated" in readme


@pytest.mark.skipif(shutil.which("node") is None, reason="node not installed")
def test_every_layout_look_passes_the_contrast_guard():
    script = f"""
globalThis.window = globalThis; globalThis.document = {{ documentElement: {{ lang: 'en' }} }};
await import({json.dumps((JS / 'color_core.js').as_uri())});
const {{ LAYOUTS }} = await import({json.dumps((JS / 'layouts.js').as_uri())});
const {{ auditLook }} = await import({json.dumps((JS / 'theme_audit.js').as_uri())});
const {{ LOOK_DEFAULTS }} = await import({json.dumps((JS / 'presets.js').as_uri())});
console.log(JSON.stringify(LAYOUTS().map((l) => [l.id, auditLook({{ ...LOOK_DEFAULTS, ...(l.look ?? {{}}) }}).map((f) => f.what + ' on ' + f.on)])));
"""
    res = subprocess.run(["node", "--input-type=module", "-e", script], capture_output=True, text=True)
    assert res.returncode == 0, res.stderr
    out = dict(json.loads(res.stdout.strip().splitlines()[-1]))
    assert out == {k: [] for k in LAYOUTS}


# --- in the browser ----------------------------------------------------------------------------------------------------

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


def open_page(browser, base, query, route="#/", width=1280):
    ctx = browser.new_context(viewport={"width": width, "height": 820})
    page = ctx.new_page()
    problems = []
    page.on("console", lambda m: problems.append(m.text) if m.type == "error" else None)
    page.on("pageerror", lambda e: problems.append(str(e)))
    page.goto(f"{base}/?mock=1&seed=1&servers=seed&skin=0&{query}{route}")
    page.wait_for_selector(".page", timeout=10000)
    page.wait_for_timeout(900)
    return page, problems


def shown(page, sel):
    return page.evaluate(f"(() => {{ const e = document.querySelector({json.dumps(sel)}); return !!e && getComputedStyle(e).display !== 'none' && e.offsetWidth > 0; }})()")


def test_crit_puts_the_launch_bar_under_the_character_and_the_changelog(browser, base):
    page, problems = open_page(browser, base, "layout=crit")
    assert page.evaluate("document.documentElement.dataset.layout") == "crit"
    assert page.locator(".home-crit > .scene").count() == 1 and page.locator(".home-crit > .home-log").count() == 1
    assert page.locator(".home-crit-launch .launch .btn-play").count() == 1               # moved out of the hero, still the same control
    assert shown(page, ".topbar-steps") and not shown(page, "#palette-button") and not shown(page, ".nav-label")
    page.locator(".home-crit-launch .launch-pick").click()
    page.wait_for_selector(".menu", timeout=4000)                                         # it still opens the instance menu
    page.keyboard.press("Escape")
    page.context.close()
    assert problems == []


def test_fastclient_labels_every_icon_and_groups_news(browser, base):
    page, problems = open_page(browser, base, "layout=fastclient")
    assert shown(page, ".nav-label") and page.evaluate("getComputedStyle(document.querySelector('.nav-label')).textTransform") == "uppercase"
    assert page.locator(".home-fast .home-news .home-log").count() == 1 and page.locator(".home-fast .home-side .home-instances").count() == 1
    page.context.close()
    assert problems == []


def test_lunar_starts_with_the_quick_play_strip_and_centres_launch(browser, base):
    page, problems = open_page(browser, base, "layout=lunar")
    order = page.evaluate("[...document.querySelector('.page').children].map((e) => e.className)")
    assert any("servers-home" in c for c in order) and order.index(next(c for c in order if "servers-home" in c)) < order.index(next(c for c in order if "home-lunar" in c))
    # The figure's column is kept free on the right, so the Launch pill sits centred in what is left.
    assert page.evaluate("parseFloat(getComputedStyle(document.querySelector('.home-lunar .scene-body')).paddingRight)") > 100
    page.context.close()
    assert problems == []


@pytest.mark.parametrize("layout", ["crit", "fastclient", "lunar"])
@pytest.mark.parametrize("width", [900, 1100, 1400])
def test_every_page_fits_in_every_layout(browser, base, layout, width):
    for route in ("#/", "#/discover", "#/instances", "#/settings?section=layout", "#/instance?id=seed-1"):
        page, problems = open_page(browser, base, f"layout={layout}", route, width)
        assert page.evaluate("(() => { const v = document.getElementById('view'); return v.scrollWidth <= v.clientWidth; })()"), (layout, width, route)
        page.context.close()
        assert problems == [], (layout, route)


def test_picking_a_layout_applies_its_colours_and_back_to_vortex_restores_them(browser, base):
    page, problems = open_page(browser, base, "", "#/settings?section=layout")
    page.click("[data-key='layout-lunar']")
    page.wait_for_function("document.documentElement.dataset.layout === 'lunar'", timeout=3000)
    assert page.evaluate("getComputedStyle(document.documentElement).getPropertyValue('--accent').trim()") == "#3fd17a"
    assert page.get_attribute("[data-key='layout-lunar']", "aria-pressed") == "true"
    page.click("[data-key='layout-vortex']")
    page.wait_for_function("document.documentElement.dataset.layout === 'vortex'", timeout=3000)
    assert page.evaluate("getComputedStyle(document.documentElement).getPropertyValue('--accent').trim()") == "#f7a830"
    page.context.close()
    assert problems == []


def test_back_and_forward_walk_the_page_history(browser, base):
    page, problems = open_page(browser, base, "layout=crit")
    page.evaluate("location.hash = '#/instances'")
    page.wait_for_timeout(700)
    page.click(".topbar-step[data-step='back']")
    page.wait_for_function("location.hash === '' || location.hash === '#/'", timeout=3000)
    page.click(".topbar-step[data-step='forward']")
    page.wait_for_function("location.hash === '#/instances'", timeout=3000)
    page.context.close()
    assert problems == []
