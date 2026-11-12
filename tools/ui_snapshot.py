"""Before/after screenshots of the real UI in mock mode, and a pixel comparison of two runs.

    python tools/ui_snapshot.py shoot <ui dir> <out dir> [--widths 900,1100,1400] [--themes dark,light] [--height 800] [--only home,settings]
    python tools/ui_snapshot.py diff <dir a> <dir b>

Dev only (playwright, pillow). Clock and random are frozen and motion is reduced, so two runs of the
same UI match byte for byte, and any difference `diff` reports is real. Used by every UI phase:
P0 proves no visual change, later phases list exactly what they changed.
"""
import argparse
import sys
import threading
from functools import partial
from http.server import SimpleHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path

# Two runs of one UI differ by a few antialiased pixels: glyphs (peak 5 of 255) and the logo's masked
# gradient (peak 26). Measured on the old tree against itself: at most 234 pixels.
NOISE_PEAK = 30
NOISE_PIXELS = 1500
THEMES = ("dark", "light", "amoled", "glass-dark", "glass-light", "high-contrast")
WIDTHS = (900, 1100, 1400)
BASE = "mock=1&seed=1&motion=reduced&skin=0"
FREEZE = """
  const now = 1793900000000; const RealDate = Date; let seed = 1;
  window.Date = class extends RealDate { constructor(...a) { super(...(a.length ? a : [now])); } static now() { return now; } };
  Math.random = () => { seed = (seed * 16807) % 2147483647; return seed / 2147483647; };
"""
STILL = "*, *::before, *::after { animation: none !important; transition: none !important; caret-color: transparent !important; }"
PAGES = {
    "home": "#/", "instances": "#/instances", "discover": "#/discover", "accounts": "#/accounts",
    "horizon": "#/horizon", "settings": "#/settings", "security": "#/security", "trash": "#/trash",
    "design": "#/design",
}
# Extra screens reached by a click or a key, starting from a page.
ACTIONS = {
    "instance": ("#/instances", "click", ".instance-card a, .instance-card, .card-interactive"),
    "palette": ("#/", "press", "Control+k"),
    "new-instance": ("#/instances", "text", "New instance"),
    "shortcuts": ("#/", "press", "?"),
}


class Quiet(SimpleHTTPRequestHandler):
    def log_message(self, *args):
        pass


def serve(root):
    server = ThreadingHTTPServer(("127.0.0.1", 0), partial(Quiet, directory=str(root)))
    threading.Thread(target=server.serve_forever, daemon=True).start()
    return server


def settle(page):
    page.wait_for_load_state("networkidle")
    page.evaluate("document.fonts.ready")
    page.add_style_tag(content=STILL)
    page.mouse.move(0, 0)
    page.wait_for_timeout(900)


def shoot(args):
    from playwright.sync_api import Error as PlaywrightError
    from playwright.sync_api import sync_playwright
    out = Path(args.out)
    out.mkdir(parents=True, exist_ok=True)
    server = serve(Path(args.ui).resolve())
    base = f"http://127.0.0.1:{server.server_address[1]}/"
    themes = args.themes.split(",") if args.themes else THEMES
    widths = [int(w) for w in args.widths.split(",")] if args.widths else WIDTHS
    only = set(args.only.split(",")) if args.only else None
    count, problems = 0, []
    with sync_playwright() as p:
        browser = p.chromium.launch()
        for theme in themes:
            for width in widths:
                ctx = browser.new_context(viewport={"width": width, "height": args.height}, reduced_motion="reduce")
                ctx.add_init_script(FREEZE)
                tab = ctx.new_page()
                tab.on("pageerror", lambda e, t=theme, w=width: problems.append(f"{t} {w}: {e}"))
                query = f"?{BASE}&theme={theme}"
                for name, route in PAGES.items():
                    if only and name not in only:
                        continue
                    tab.goto("about:blank")
                    tab.goto(f"{base}{query}{route}")
                    settle(tab)
                    tab.screenshot(path=out / f"{theme}-{width}-{name}.png", full_page=True)
                    count += 1
                for name, (route, kind, what) in ACTIONS.items():
                    if only and name not in only:
                        continue
                    tab.goto("about:blank")
                    tab.goto(f"{base}{query}{route}")
                    settle(tab)
                    try:
                        if kind == "press":
                            tab.keyboard.press(what)
                        elif kind == "text":
                            tab.get_by_text(what, exact=True).first.click(timeout=2000)
                        else:
                            tab.locator(what).first.click(timeout=2000)
                    except PlaywrightError as e:
                        problems.append(f"{theme} {width} {name}: {type(e).__name__}")
                        continue
                    settle(tab)
                    tab.screenshot(path=out / f"{theme}-{width}-{name}.png", full_page=True)
                    count += 1
                ctx.close()
        browser.close()
    server.shutdown()
    print(f"{count} screenshots in {out}")
    for line in problems:
        print("problem:", line)
    return 1 if problems else 0


def diff(args):
    from PIL import Image, ImageChops
    a, b = Path(args.a), Path(args.b)
    names = sorted({f.name for f in a.glob("*.png")} | {f.name for f in b.glob("*.png")})
    same, noisy, changed = 0, 0, []
    for name in names:
        fa, fb = a / name, b / name
        if not fa.exists() or not fb.exists():
            changed.append(f"{name}: only in one run")
            continue
        if fa.read_bytes() == fb.read_bytes():
            same += 1
            continue
        ia, ib = Image.open(fa).convert("RGB"), Image.open(fb).convert("RGB")
        if ia.size != ib.size:
            changed.append(f"{name}: size {ia.size} vs {ib.size}")
            continue
        delta = ImageChops.difference(ia, ib)
        hist = delta.convert("L").histogram()
        count = sum(hist[1:])
        peak = max(i for i, v in enumerate(hist) if v)
        if peak <= NOISE_PEAK and count <= NOISE_PIXELS:
            noisy += 1
        else:
            changed.append(f"{name}: {count} pixels, peak {peak}, in {delta.getbbox()}")
    print(f"{same} identical, {noisy} within raster noise, {len(changed)} different, of {len(names)}")
    for line in changed:
        print(line)
    return 1 if changed else 0


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    sub = parser.add_subparsers(dest="cmd", required=True)
    s = sub.add_parser("shoot")
    s.add_argument("ui")
    s.add_argument("out")
    s.add_argument("--widths")
    s.add_argument("--themes")
    s.add_argument("--only", help="comma list of page or action names, e.g. home,settings")
    s.add_argument("--height", type=int, default=800, help="pages scroll inside the window: tall covers more")
    d = sub.add_parser("diff")
    d.add_argument("a")
    d.add_argument("b")
    args = parser.parse_args()
    return shoot(args) if args.cmd == "shoot" else diff(args)


if __name__ == "__main__":
    sys.exit(main())
