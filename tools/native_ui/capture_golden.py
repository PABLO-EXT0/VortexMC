"""Golden screenshots of the webview UI: the visual spec for the native UI (docs/native-ui/golden/).

    python tools/native_ui/capture_golden.py [--out DIR] [--only home,settings] [--layouts vortexmc,...] [--quick]
    python tools/native_ui/capture_golden.py interactions      # rewrite golden/interactions.json from the ledger

Drives vortexmc/ui in mock mode (?mock=1, clock and random frozen, motion still) through tools/ui_snapshot.py, so it needs
only playwright + chromium + pillow, no backend. Matrix: layout x theme x locale x window size x page; the full cross
product is too big to commit, so the vortex layout gets every theme and every other layout gets dark, light and
glass-dark. PNGs are quantised to 64 colours. Only `en` exists in vortexmc/ui/js/i18n today, so the second locale
the plan asks for cannot be captured yet; add it to LOCALES when a second file lands.
"""
import argparse
import json
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "tools"))
import ui_snapshot as snap  # noqa: E402

LAYOUTS = ("vortex", "prismlayout", "xmcllayout", "critlayout", "leatherlayout")
LAYOUT_THEMES = ("dark", "light", "glass-dark")
SIZES = ((1100, 800), (1400, 900))
LOCALES = ("en",)
# The mock backend starts with VortexMC's look; a layout's own look is applied the way the layout picker does it
# (as tools/critlayout_qa.py does), then the theme under test.
LOOK = """async ([id, theme]) => { const { REGISTRY } = await import('./js/layouts/registry.js'); const { commit } = await import('./js/theme.js');
  const l = REGISTRY.find((e) => e.id === id); commit({ layout: id, nav: l.nav, density: l.density, preset_id: '', ...l.look, theme, theme_id: theme }); }"""


def look(tab, layout, theme):
    if layout != "vortex":
        tab.evaluate(f"({LOOK})", [layout, theme])
        tab.wait_for_timeout(300)


def quantise(path: Path):
    from PIL import Image
    Image.open(path).convert("RGB").quantize(64, method=Image.Quantize.MEDIANCUT).save(path, optimize=True)


def capture(args) -> int:
    from playwright.sync_api import Error as PlaywrightError
    from playwright.sync_api import sync_playwright
    out = Path(args.out)
    out.mkdir(parents=True, exist_ok=True)
    server = snap.serve(ROOT / "vortexmc" / "ui")
    base = f"http://127.0.0.1:{server.server_address[1]}/index.dev.html"
    only = set(args.only.split(",")) if args.only else None
    layouts = args.layouts.split(",") if args.layouts else LAYOUTS
    sizes = SIZES[:1] if args.quick else SIZES
    count, problems = 0, []
    with sync_playwright() as p:
        browser = p.chromium.launch()
        for layout in layouts:
            themes = snap.THEMES if layout == "vortex" else LAYOUT_THEMES
            if args.quick:
                themes = themes[:1]
            for theme in themes:
                for (w, h) in sizes:
                    ctx = browser.new_context(viewport={"width": w, "height": h}, reduced_motion="reduce")
                    ctx.add_init_script(snap.FREEZE)
                    tab = ctx.new_page()
                    tab.on("pageerror", lambda e, k=(layout, theme, w): problems.append(f"{k}: {e}"))
                    for loc in LOCALES:
                        query = f"?{snap.BASE}&theme={theme}&layout={layout}&lang={loc}"
                        for name, route in snap.PAGES.items():
                            if only and name not in only:
                                continue
                            tab.goto("about:blank")
                            tab.goto(f"{base}{query}{route}")
                            snap.settle(tab)
                            look(tab, layout, theme)
                            snap.settle(tab)
                            f = out / f"{layout}-{theme}-{loc}-{w}x{h}-{name}.png"
                            tab.screenshot(path=f, full_page=False)
                            quantise(f)
                            count += 1
                        for name, (route, kind, what) in snap.ACTIONS.items():
                            if only and name not in only:
                                continue
                            tab.goto("about:blank")
                            tab.goto(f"{base}{query}{route}")
                            snap.settle(tab)
                            look(tab, layout, theme)
                            try:
                                if kind == "press":
                                    tab.keyboard.press(what)
                                elif kind == "text":
                                    tab.get_by_text(what, exact=True).first.click(timeout=2000)
                                else:
                                    tab.locator(what).first.click(timeout=2000)
                            except PlaywrightError as e:
                                problems.append(f"{layout} {theme} {w} {name}: {type(e).__name__}")
                                continue
                            snap.settle(tab)
                            f = out / f"{layout}-{theme}-{loc}-{w}x{h}-{name}.png"
                            tab.screenshot(path=f, full_page=False)
                            quantise(f)
                            count += 1
                    ctx.close()
        browser.close()
    server.shutdown()
    size = sum(f.stat().st_size for f in out.glob("*.png")) / 1e6
    print(f"{count} screenshots, {size:.1f} MB in {out}")
    for line in problems:
        print("problem:", line)
    return 1 if problems else 0


def interactions() -> int:
    """Per page: the click paths (tools/ui_snapshot.py ACTIONS) plus every control, dialog, event and bridge call the
    ledger lists for it. U9 turns each entry into a Rust interaction test."""
    led = ROOT / "docs" / "native-ui" / "ledger"
    load = lambda k: json.loads((led / f"{k}.json").read_text())
    pages = {r["id"].split("/")[1]: {"source": r["source"], "paths": [], "dialogs": [], "bridge_calls": [], "controls": [], "events": []}
             for r in load("page")}
    for name, (route, kind, what) in snap.ACTIONS.items():
        page = {"#/": "home", "#/instances": "instances"}.get(route)
        if page in pages:
            pages[page]["paths"].append({"name": name, "start": route, "action": kind, "target": what})
    def owner(src):
        s = src.split("js/", 1)[1]
        return s.split("/")[1] if s.startswith("pages/") and s.count("/") > 1 else Path(s).stem
    for kind, field in (("dialog", "dialogs"), ("bridge_call", "bridge_calls"), ("setting_control", "controls"), ("event_use", "events")):
        for r in load(kind):
            o = owner(r["source"].split(":")[0])
            o = "settings" if kind == "setting_control" else o
            if o in pages:
                pages[o][field].append(r["id"])
    path = ROOT / "docs" / "native-ui" / "golden" / "interactions.json"
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(json.dumps(pages, indent=1) + "\n")
    print(f"{len(pages)} pages -> {path}")
    return 0


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("cmd", nargs="?", default="capture", choices=("capture", "interactions"))
    ap.add_argument("--out", default=str(ROOT / "docs" / "native-ui" / "golden"))
    ap.add_argument("--only")
    ap.add_argument("--layouts")
    ap.add_argument("--quick", action="store_true", help="one theme, one size: a smoke run")
    a = ap.parse_args()
    return interactions() if a.cmd == "interactions" else capture(a)


if __name__ == "__main__":
    sys.exit(main())
