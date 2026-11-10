"""App layouts (js/layouts/registry.js, js/layouts.js, css/layouts/, pages/home/compose.js): the registry, the setting, first
paint, readable colours for every layout's look, Home's structure before and after the move to one engine, and each layout in
headless Chromium (shell, Home arrangement, picking one in Settings, no overflow)."""
import json
import re
import shutil
import subprocess
from pathlib import Path

import pytest

from vortexmc.core.config import DEFAULTS, LAYOUTS, ConfigStore
from vortexmc.core.paths import ui_dir
from vortexmc.core.uiserver import UIServer
from vortexmc.main import boot_query

UI = ui_dir()
JS = UI / "js"
GOLDEN = Path(__file__).parent / "golden" / "home_structure.json"
BEFORE = ("vortex", "crit", "fastclient", "lunar")      # the layouts that existed before the registry; their Home DOM must not change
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
def test_layout_setting_defaults_validates_and_reaches_first_paint(tmp_path):
    ids = tuple(e["id"] for e in registry()["entries"])
    assert DEFAULTS["ui"]["layout"] == "vortex" and LAYOUTS == ids and ids[0] == "vortex" and len(ids) == 15
    path = tmp_path / "config.json"
    path.write_text(json.dumps({"version": 7, "ui": {"layout": "netscape"}}))
    store = ConfigStore(path)
    store.load()
    assert store.get()["ui"]["layout"] == "vortex"
    assert "layout=" not in boot_query(DEFAULTS["ui"]) and "layout=lunar" in boot_query({**DEFAULTS["ui"], "layout": "lunar"})
    pre = (JS / "preboot.js").read_text(encoding="utf-8")
    assert "root.dataset.layout" in pre and "q.get('layout')" in pre
    assert tuple(re.search(r"\^\(([a-z0-9|]+)\)\$/\.test\(ui\.layout\)", pre).group(1).split("|")) == ids   # preboot's own list
    layouts_js = (JS / "layouts.js").read_text(encoding="utf-8")
    assert "LAYOUT_IDS = REGISTRY.map" in layouts_js and "['vortex'" not in layouts_js       # derived, never retyped


@pytest.mark.skipif(not NODE, reason="node not installed")
def test_registry_entries_are_valid_and_complete():
    reg = registry()
    assert reg["problems"] == []
    for e in reg["entries"]:
        assert (UI / "css" / "layouts" / f"{e['id']}.css").exists() or e["id"] == "vortex", e["id"]
        assert f"layouts.{e['id']}_hint" in json.loads((JS / "i18n" / "en.json").read_text(encoding="utf-8")), e["id"]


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


@pytest.mark.skipif(not NODE, reason="node not installed")
def test_layout_css_is_scoped_and_uses_tokens_only():
    entries = [e for e in registry()["entries"] if e["id"] != "vortex"]
    for e in entries:
        name, home = e["id"], f".{e['css']}"
        css = (UI / "css" / "layouts" / f"{name}.css").read_text(encoding="utf-8")
        assert not re.search(r"#[0-9a-fA-F]{3,8}\b|rgba?\(", css), name
        for rule in re.findall(r"^([^{}/@\s][^{]*)\{", css, re.M):
            for sel in top_level(rule):
                assert f'[data-layout="{name}"]' in sel or sel.startswith(home), (name, sel)
    kit = (UI / "css" / "layouts" / "kit.css").read_text(encoding="utf-8")
    assert not re.search(r"#[0-9a-fA-F]{3,8}\b|rgba?\(", kit)
    assert all(re.search(r"data-layout=", sel) for rule in re.findall(r"^([^{}/@\s][^{]*)\{", kit, re.M) for sel in top_level(rule))
    html = (UI / "index.html").read_text(encoding="utf-8")
    assert all(f"css/layouts/{n}.css" in html for n in ("base", "kit", *[e["id"] for e in entries]))
    readme = (UI.parent.parent / "README.md").read_text(encoding="utf-8")
    assert "### App layouts" in readme and "not affiliated" in readme
    assert all(e["name"].split(" / ")[0] in readme for e in entries), "every layout is credited in README.md"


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


@pytest.mark.parametrize("layout", LAYOUTS[1:])
@pytest.mark.parametrize("width", [900, 1400])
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


def test_home_structure_of_the_existing_layouts_is_unchanged_by_the_engine(browser, base):
    """The golden file was recorded from the hand-written composers before they became registry data."""
    from layoutfx import home_structure
    golden = json.loads(GOLDEN.read_text(encoding="utf-8"))
    for layout in BEFORE:
        assert home_structure(browser, base, layout) == golden[layout], layout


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


@pytest.mark.skipif(not NODE, reason="node not installed")
def test_thumbnails_are_drawn_from_the_region_data(browser, base):
    page, problems = open_page(browser, base, "", "#/settings?section=layout")
    for e in registry()["entries"]:
        assert page.locator(f"[data-key='layout-{e['id']}'] .layout-mini i").count() == len(e["thumb"]), e["id"]
    page.context.close()
    assert problems == []


@pytest.mark.skipif(not NODE, reason="node not installed")
def test_picking_a_layout_also_sets_its_navigation_and_density(browser, base):
    page, problems = open_page(browser, base, "", "#/settings?section=layout")
    for e in registry()["entries"]:
        page.click(f"[data-key='layout-{e['id']}']")
        page.wait_for_function(f"document.documentElement.dataset.layout === '{e['id']}'", timeout=3000)
        assert page.evaluate("[document.documentElement.dataset.nav, document.documentElement.dataset.density]") == [e["nav"], e["density"]], e["id"]
    page.context.close()
    assert problems == []


ICON_LAYOUTS = ("crit", "lunar", "modrinth", "badlion", "gdlauncher", "minimal")      # their tabs are icons only; the name shows on hover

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


@pytest.mark.parametrize("layout", ICON_LAYOUTS)
def test_icon_layouts_name_each_tab_on_hover_in_both_navigations(browser, base, layout):
    for nav in ("sidebar", "top"):
        page, problems = open_page(browser, base, f"layout={layout}&nav={nav}")
        assert not shown(page, ".nav-label"), (layout, nav)
        item = page.locator('.nav-item[data-id="instances"]')
        item.hover()
        page.wait_for_selector(".rail-tip.is-shown", timeout=4000)
        tip, at = page.locator(".rail-tip.is-shown").bounding_box(), item.bounding_box()
        assert page.locator(".rail-tip.is-shown").inner_text() == item.get_attribute("aria-label")
        if nav == "top":
            assert tip["y"] >= at["y"] + at["height"] - 1 and abs((tip["x"] + tip["width"] / 2) - (at["x"] + at["width"] / 2)) < 12   # under the icon
        else:
            assert tip["x"] >= at["x"] + at["width"] - 1                                                                               # beside it
        page.context.close()
        assert problems == []


def test_labelled_tabs_get_no_tooltip(browser, base):
    for layout in ("vortex", "fastclient", "prism"):
        page, _ = open_page(browser, base, f"layout={layout}&nav=top")
        page.locator('.nav-item[data-id="instances"]').hover()
        page.wait_for_timeout(700)
        assert page.locator(".rail-tip.is-shown").count() == 0, layout
        page.context.close()


def test_crit_top_tabs_keep_the_rails_groups_and_the_launch_bar_on_screen(browser, base):
    page, problems = open_page(browser, base, "layout=crit&nav=top", "#/", 1280)
    left = page.evaluate("Object.fromEntries([...document.querySelectorAll('.nav-item')].map((e) => [e.dataset.id, Math.round(e.getBoundingClientRect().left)]))")
    assert left["home"] < left["instances"] < left["discover"] < left["horizon"] < left["accounts"] < left["settings"]
    assert left["accounts"] - left["horizon"] > 300                                      # Accounts and Settings sit at the far end
    assert page.evaluate("document.querySelector('.nav-sep:not(.nav-sep-foot)').getBoundingClientRect().height") > 8   # a hairline between the groups
    bar = page.locator(".home-crit-launch .btn-play").bounding_box()
    page.context.close()
    side, _ = open_page(browser, base, "layout=crit&nav=sidebar", "#/", 1280)
    assert abs(side.locator(".home-crit-launch .btn-play").bounding_box()["y"] - bar["y"]) <= 2   # the tab bar is subtracted from the scene's height: the Launch bar sits where it does beside the rail
    side.context.close()
    assert problems == []


def test_prism_keeps_its_side_panel_to_the_buttons(browser, base):
    page, _ = open_page(browser, base, "layout=prism&nav=top")
    assert not shown(page, ".home-prism > .home-side > .scene .scene-stage") and shown(page, ".home-prism > .home-side > .scene .btn-play, .home-prism > .home-side > .scene .btn-primary")
    page.context.close()
