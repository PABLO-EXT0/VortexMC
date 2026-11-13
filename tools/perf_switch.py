"""Frame times while the backdrop swaps: Home (wallpaper A, glass) -> an instance page with its own wallpaper B -> Home, repeated.
Dev only (playwright, Pillow). Headless Chromium paints in software, so absolute numbers are worse than on a GPU: compare runs.

    python tools/perf_switch.py [--rounds 4] [--theme glass-dark] [--size 2560x1440]
"""
from __future__ import annotations

import argparse
import base64
import io
import json
import random
import statistics
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT))


def picture(seed: int, w: int, h: int) -> str:
    from PIL import Image, ImageDraw, ImageFilter
    rnd = random.Random(seed)
    im = Image.new("RGB", (w, h))
    d = ImageDraw.Draw(im)
    c1, c2 = [tuple(rnd.randrange(30, 230) for _ in range(3)) for _ in range(2)]
    for y in range(h):
        t = y / h
        d.line([(0, y), (w, y)], fill=tuple(int(a + (b - a) * t) for a, b in zip(c1, c2)))
    for _ in range(140):
        x, y, r = rnd.randrange(w), rnd.randrange(h), rnd.randrange(40, 300)
        d.ellipse([x - r, y - r, x + r, y + r], fill=tuple(rnd.randrange(0, 255) for _ in range(3)))
    im = im.filter(ImageFilter.GaussianBlur(6))
    buf = io.BytesIO()
    im.save(buf, "JPEG", quality=88)
    return "data:image/jpeg;base64," + base64.b64encode(buf.getvalue()).decode()


PROBE = """() => { window.__f = []; let last = performance.now(); const tick = (n) => { window.__f.push(n - last); last = n; window.__raf = requestAnimationFrame(tick); }; window.__raf = requestAnimationFrame(tick);
  window.__long = []; try { new PerformanceObserver((l) => l.getEntries().forEach((e) => window.__long.push(e.duration))).observe({ entryTypes: ['longtask'] }); } catch (e) {} }"""


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--rounds", type=int, default=4)
    ap.add_argument("--theme", default="glass-dark")
    ap.add_argument("--size", default="2560x1440")
    ap.add_argument("--viewport", default="1400x860")
    ap.add_argument("--layout", default="vortex")
    ap.add_argument("--no-look", action="store_true", help="control: no wallpapers, no bound look (only the page change)")
    ap.add_argument("--skin", default="0", help="1 = the 3D player on Home (skin=1)")
    ap.add_argument("--no-vt", action="store_true", help="experiment: no View Transition")
    ap.add_argument("--no-blur", action="store_true", help="experiment: backdrop-filter off")
    args = ap.parse_args()
    w, h = map(int, args.size.split("x"))
    vw, vh = map(int, args.viewport.split("x"))
    from playwright.sync_api import sync_playwright
    from vortexmc.core.paths import ui_dir
    from vortexmc.core.uiserver import UIServer
    a, b = picture(1, w, h), picture(2, w, h)
    server = UIServer(ui_dir())
    base = server.start()
    out = {}
    with sync_playwright() as p:
        browser = p.chromium.launch()
        page = browser.new_page(viewport={"width": vw, "height": vh})
        page.goto(f"{base}/index.dev.html?mock=1&seed=1&servers=seed&skin={args.skin}&layout={args.layout}#/")
        page.wait_for_selector(".page", timeout=15000)
        page.wait_for_timeout(1500)
        if not args.no_look:
          page.evaluate("""async ([a, b, theme]) => {
          const { commit } = await import('./js/theme.js');
          const values = { theme: theme.startsWith('glass') ? theme.replace('glass-', '') : theme, theme_id: theme, surface_style: theme.startsWith('glass') ? 'glass' : 'auto', bg_blur: 12, bg_dim: 30 };
          commit({ ...values, bg_image: a, presets: [{ id: 'i-seed-1', name: 'x', values: { ...values, bg_image: b } }], instance_presets: { 'seed-1': 'i-seed-1' } });
        }""", [a, b, args.theme])
        else:
          page.evaluate("""async (theme) => { const { commit } = await import('./js/theme.js'); commit({ theme: 'dark', theme_id: theme, surface_style: 'glass' }); }""", args.theme)
        page.wait_for_timeout(1500)
        if args.no_vt:
            page.evaluate("document.startViewTransition = undefined")
        if args.no_blur:
            page.evaluate("(() => { const s = new CSSStyleSheet(); s.replaceSync('*{backdrop-filter:none!important}'); document.adoptedStyleSheets = [...document.adoptedStyleSheets, s]; })()")
        print("baked:", page.evaluate("document.documentElement.dataset.bgBaked"), file=sys.stderr)
        page.evaluate(PROBE)
        gaps = []
        for _ in range(args.rounds):
            for hash_ in ("#/instance?id=seed-1", "#/"):
                page.evaluate("window.__f.length = 0; window.__long.length = 0")
                page.evaluate("(h) => { location.hash = h; }", hash_)
                page.wait_for_timeout(1400)
                gaps.append(page.evaluate("({ f: window.__f.slice(), l: window.__long.slice() })"))
        frames = [x for g in gaps for x in g["f"]]
        longs = [x for g in gaps for x in g["l"]]
        worst = [max(g["f"]) for g in gaps if g["f"]]
        out = {"frames": len(frames), "median_ms": round(statistics.median(frames), 1), "p95_ms": round(sorted(frames)[int(len(frames) * 0.95)], 1), "worst_frame_per_switch_ms": [round(x) for x in worst],
               "frames_over_32ms": sum(1 for x in frames if x > 32), "frames_over_100ms": sum(1 for x in frames if x > 100), "long_tasks": len(longs), "long_task_total_ms": round(sum(longs))}
        browser.close()
    server.stop()
    print(json.dumps(out))
    return 0


if __name__ == "__main__":
    sys.exit(main())
