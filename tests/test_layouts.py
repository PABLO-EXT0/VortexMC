"""App layouts (js/layouts/registry.js, js/layouts.js, css/layouts/, pages/home/compose.js): the registry, the setting, first
paint, readable colours for every layout's look, Home's structure, and each layout in headless Chromium. The tests are written over the registry so a layout added later (docs: LAYOUT_GUIDE.md) is covered as it lands.
Saved settings naming a deleted layout: tests/test_layout_fallback.py."""
import json
import re
import shutil
import subprocess
from pathlib import Path

import pytest

from vortexmc.core.config import DEFAULTS, LAYOUTS
from vortexmc.core.paths import ui_dir
from vortexmc.core.uiserver import UIServer
from vortexmc.main import boot_query

UI = ui_dir()
JS = UI / "js"
GOLDEN = Path(__file__).parent / "golden" / "home_structure.json"
NODE = shutil.which("node") is not None


def registry():
    """The registry as plain data, read by node, so Python never keeps a second copy of it."""
    script = f"""
const m = await import({json.dumps((JS / 'layouts' / 'registry.js').as_uri())});
console.log(JSON.stringify({{ entries: m.REGISTRY, problems: m.validate(), pieces: m.PIECES }}));
"""
    res = subprocess.run(["node", "--input-type=module", "-e", script], capture_output=True, text=True)
    assert res.returncode == 0, res.stderr
    return json.loads(res.stdout.strip().splitlines()[-1])


@pytest.mark.skipif(not NODE, reason="node not installed")
def test_layout_setting_defaults_validates_and_reaches_first_paint():
    ids = tuple(e["id"] for e in registry()["entries"])
    assert DEFAULTS["ui"]["layout"] == "vortex" and LAYOUTS == ids and ids[0] == "vortex"
    assert "layout=" not in boot_query(DEFAULTS["ui"])
    pre = (JS / "preboot.js").read_text(encoding="utf-8")
    assert "root.dataset.layout" in pre and "q.get('layout')" in pre
    assert tuple(re.search(r"\^\(([a-z0-9|]+)\)\$/\.test\(ui\.layout\)", pre).group(1).split("|")) == ids   # preboot's own list
    layouts_js = (JS / "layouts.js").read_text(encoding="utf-8")
    assert "LAYOUT_IDS = REGISTRY.map" in layouts_js and "['vortex'" not in layouts_js       # derived, never retyped


@pytest.mark.skipif(not NODE, reason="node not installed")
def test_registry_entries_are_valid_and_complete():
    reg = registry()
    assert reg["problems"] == []
    strings = json.loads((JS / "i18n" / "en.json").read_text(encoding="utf-8"))
    html = (UI / "index.dev.html").read_text(encoding="utf-8")   # index.html is the bundle: one stylesheet
    for e in reg["entries"]:
        assert e["id"] == "vortex" or (UI / "css" / "layouts" / f"{e['id']}.css").exists(), e["id"]
        assert e["id"] == "vortex" or f"css/layouts/{e['id']}.css" in html, e["id"]
        assert e["hint"] in strings, e["id"]
    assert not [p for p in (UI / "css" / "layouts").glob("*.css") if p.stem not in {e["id"] for e in reg["entries"]}], "a layout stylesheet without a registry entry"


@pytest.mark.skipif(not NODE, reason="node not installed")
def test_layout_css_is_scoped_and_uses_tokens_only():
    for e in [e for e in registry()["entries"] if e["id"] != "vortex"]:
        css = (UI / "css" / "layouts" / f"{e['id']}.css").read_text(encoding="utf-8")
        assert not re.search(r"#[0-9a-fA-F]{3,8}\b|rgba?\(", css), e["id"]
        for rule in re.findall(r"^([^{}/@\s][^{]*)\{", css, re.M):
            assert f'[data-layout="{e["id"]}"]' in rule or rule.startswith(f".{e['css']}"), (e["id"], rule)


@pytest.mark.skipif(not NODE, reason="node not installed")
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


@pytest.mark.parametrize("layout", ["vortex", *("crit", "prism", "minimal")])    # the extra ids were deleted: they must show VortexMC
@pytest.mark.parametrize("width", [900, 1400])
def test_every_page_fits_and_a_deleted_layout_in_the_url_shows_vortex(browser, base, layout, width):
    for route in ("#/", "#/discover", "#/instances", "#/settings?section=layout", "#/instance?id=seed-1"):
        page, problems = open_page(browser, base, f"layout={layout}", route, width)
        assert page.evaluate("document.documentElement.dataset.layout") == "vortex"
        assert page.evaluate("(() => { const v = document.getElementById('view'); return v.scrollWidth <= v.clientWidth; })()"), (layout, width, route)
        page.context.close()
        assert problems == [], (layout, route)


def test_settings_layout_page_offers_every_layout(browser, base):
    page, problems = open_page(browser, base, "", "#/settings?section=layout")
    assert page.locator('input[name="layout"]').evaluate_all("(els) => els.map((e) => e.value)") == list(LAYOUTS)
    assert page.locator('input[name="layout"]:checked').get_attribute("value") == "vortex"
    page.context.close()
    assert problems == []


def test_home_structure_is_unchanged(browser, base):
    from layoutfx import home_structure
    golden = json.loads(GOLDEN.read_text(encoding="utf-8"))
    assert home_structure(browser, base, "vortex") == golden["vortex"]


@pytest.mark.skipif(not NODE, reason="node not installed")
def test_home_renders_every_region_of_every_layout_from_the_registry(browser, base):
    for e in registry()["entries"]:
        page, problems = open_page(browser, base, f"layout={e['id']}")
        want = []
        def walk(n, want=want):
            if isinstance(n, dict) and n.get("class") and not n.get("skipEmpty"):
                want.append(n["class"].replace("$css", e["css"]).split()[-1] if n["class"].strip() else None)
            for k in (n.get("kids", []) if isinstance(n, dict) else []):
                walk(k)
        for n in e["home"]:
            walk(n)
        for cls in filter(None, want):
            assert page.locator(f".page .{cls}").count() >= 1, (e["id"], cls)
        assert page.locator(".page .btn-play").count() >= 1, e["id"]              # Launch is always reachable
        page.context.close()
        assert problems == [], e["id"]


FITS = """(() => {
  const box = (e) => e.getBoundingClientRect();
  const touch = (a, b) => a.width && b.width && a.left < b.right - 1 && b.left < a.right - 1 && a.top < b.bottom - 1 && b.top < a.bottom - 1;
  const view = document.getElementById('view'), nav = document.querySelector('.nav');
  const items = [...document.querySelectorAll('.nav-item')].map(box);
  const tag = document.querySelector('.scene-tag');
  return {
    wide: document.documentElement.scrollWidth > innerWidth + 1 || view.scrollWidth > view.clientWidth + 1,
    clipped: nav.scrollWidth > nav.clientWidth + 1,
    crowded: items.some((a, i) => items.some((b, j) => j > i && touch(a, b))),
    onFigure: !!tag && [...document.querySelectorAll('.scene-head > *')].some((e) => touch(box(e), box(tag))),
  };
})()"""


@pytest.mark.parametrize("layout", LAYOUTS)
@pytest.mark.parametrize("nav", ["sidebar", "top"])
@pytest.mark.parametrize("width", [900, 1280])
def test_every_layout_holds_together_with_the_sidebar_and_with_top_tabs(browser, base, layout, nav, width):
    page, problems = open_page(browser, base, f"layout={layout}&nav={nav}", "#/", width)
    assert page.evaluate("document.documentElement.dataset.nav") == nav
    assert page.evaluate(FITS) == {"wide": False, "clipped": False, "crowded": False, "onFigure": False}, (layout, nav, width)
    page.context.close()
    assert problems == []


def test_labelled_tabs_get_no_tooltip(browser, base):
    page, _ = open_page(browser, base, "layout=vortex&nav=top")
    page.locator('.nav-item[data-id="instances"]').hover()
    page.wait_for_timeout(700)
    assert page.locator(".rail-tip.is-shown").count() == 0
    page.context.close()
