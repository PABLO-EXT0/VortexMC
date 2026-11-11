"""Visual audit of every layout in every theme: renders each combination in headless Chromium (mock mode), probes the
DOM for overflow, overlap, clipped text, off-screen controls and row misalignment, and optionally saves screenshots.

    python tools/layout_audit.py [--layouts a,b] [--themes dark,light] [--widths 900,1280] [--navs sidebar,top]
                                 [--routes "#/,#/instances"] [--shots out_dir] [--out report.json]

Dev only (playwright). Prints one line per finding and exits 1 when there is any. Results are written to --out as they
come in, so a long run can be stopped and read.
"""
from __future__ import annotations

import argparse
import json
import subprocess
import sys
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
SERVE = """
import sys, time
sys.path.insert(0, sys.argv[1])
from pathlib import Path
from vortexmc.core.uiserver import UIServer
print(UIServer(Path(sys.argv[1]) / 'vortexmc/ui').start(), flush=True)
time.sleep(7200)
"""
LAYOUTS = ("vortex", "crit", "fastclient", "lunar", "prism", "modrinth", "curseforge", "official", "sklauncher",
           "badlion", "pcl", "atlauncher", "gdlauncher", "console", "minimal")
THEMES = ("dark", "light", "amoled", "glass-dark", "glass-light", "high-contrast")
ROUTES = ("#/", "#/instances", "#/discover", "#/accounts", "#/settings?section=layout", "#/instance?id=seed-1")
BASE = "mock=1&seed=1&servers=seed&skin=0&motion=reduced"

PROBE = r"""() => {
  const out = [];
  const W = innerWidth, de = document.documentElement;
  const vis = (e) => { const r = e.getBoundingClientRect(); const s = getComputedStyle(e);
    return r.width > 0 && r.height > 0 && s.visibility !== 'hidden' && s.display !== 'none' && s.opacity !== '0'; };
  const name = (e) => (e.tagName.toLowerCase() + (e.id ? '#' + e.id : '') + '.' + String(e.className && e.className.baseVal !== undefined ? '' : e.className).trim().split(/\s+/).slice(0, 2).join('.')).slice(0, 60);
  const skip = (e) => e.closest('.sr-only, [hidden], svg, canvas, .scene-clip, .tabs, .toast-stack, [aria-hidden="true"], .skeleton, .vlist, .tooltip');

  if (de.scrollWidth > W + 1) out.push({ kind: 'page-hscroll', detail: de.scrollWidth - W });
  const view = document.getElementById('view');
  if (view && view.scrollWidth > view.clientWidth + 1) out.push({ kind: 'view-hscroll', detail: view.scrollWidth - view.clientWidth });

  // Controls pushed off the right/left edge of the window.
  for (const e of document.querySelectorAll('button, a, input, select, .nav-item, .btn, .chip, .card')) {
    if (skip(e) || !vis(e)) continue;
    const r = e.getBoundingClientRect();
    if (getComputedStyle(e).position === 'fixed') continue;
    if (r.right > W + 1 || r.left < -1) out.push({ kind: 'off-screen', el: name(e), detail: Math.round(r.left) + '..' + Math.round(r.right) });
  }

  // Text cut off without an ellipsis: a clipping box whose content is wider than it and that is not a deliberate ellipsis.
  for (const e of document.querySelectorAll('button, a, .btn, .chip, .nav-item, label, h1, h2, h3, .badge, .pill, .tab')) {
    if (skip(e) || !vis(e)) continue;
    if (e.matches('.nav-item') && e.getBoundingClientRect().width < 70) continue;   // icon rail: the label is hidden on purpose
    const s = getComputedStyle(e);
    if (e.scrollWidth > e.clientWidth + 1 && /hidden|clip/.test(s.overflowX) && s.textOverflow !== 'ellipsis' && !/auto|scroll/.test(s.overflowX))
      out.push({ kind: 'clipped-text', el: name(e), detail: e.scrollWidth - e.clientWidth, text: (e.textContent || '').trim().slice(0, 30) });
  }

  // Siblings that overlap inside the same flex/grid parent.
  const overlap = (a, b) => a.left < b.right - 1.5 && b.left < a.right - 1.5 && a.top < b.bottom - 1.5 && b.top < a.bottom - 1.5;
  for (const p of document.querySelectorAll('.nav, .page-head, .toolbar, .actions, .scene-head, .btn-row, .tabs, .filters, header, nav')) {
    if (skip(p) || !vis(p)) continue;
    const kids = [...p.children].filter((k) => vis(k) && !['absolute', 'fixed'].includes(getComputedStyle(k).position));
    const boxes = kids.map((k) => k.getBoundingClientRect());
    for (let i = 0; i < kids.length; i++) for (let j = i + 1; j < kids.length; j++)
      if (overlap(boxes[i], boxes[j])) out.push({ kind: 'overlap', el: name(p), detail: name(kids[i]) + ' x ' + name(kids[j]) });
  }

  // Misalignment: items of one row (same parent, centred row) whose vertical centres drift apart by more than 2px.
  for (const p of document.querySelectorAll('.nav, .toolbar, .actions, .btn-row, .page-head, .filters')) {
    if (skip(p) || !vis(p)) continue;
    const s = getComputedStyle(p);
    if (!/flex/.test(s.display) || s.flexDirection.startsWith('column') || s.flexWrap !== 'nowrap') continue;
    const kids = [...p.children].filter((k) => vis(k) && !['absolute', 'fixed'].includes(getComputedStyle(k).position));
    const mids = kids.map((k) => { const r = k.getBoundingClientRect(); return r.top + r.height / 2; });
    if (kids.length > 1 && s.alignItems === 'center' && Math.max(...mids) - Math.min(...mids) > 2.5)
      out.push({ kind: 'misaligned-row', el: name(p), detail: (Math.max(...mids) - Math.min(...mids)).toFixed(1) });
  }

  // Equal-looking siblings (cards, nav items) with different sizes in one row.
  for (const p of document.querySelectorAll('.nav, .cards, .grid, .instance-grid, .tiles')) {
    if (skip(p) || !vis(p)) continue;
    const kids = [...p.children].filter(vis).map((k) => k.getBoundingClientRect());
    const rows = {};
    kids.forEach((r) => { (rows[Math.round(r.top / 4)] ||= []).push(r); });
    for (const row of Object.values(rows)) if (row.length > 2) {
      const hs = row.map((r) => r.height);
      if (Math.max(...hs) - Math.min(...hs) > 2 && /grid|cards|tiles/.test(p.className)) out.push({ kind: 'uneven-row', el: name(p), detail: hs.map(Math.round).join('/') });
    }
  }

  // The top bar is one row: everything in it sits inside its height (a wrapped grid pushes tools onto a second row over the page).
  const tb = document.querySelector('.topbar');
  if (tb && vis(tb)) { const t = tb.getBoundingClientRect();
    for (const k of tb.children) if (vis(k) && k.getBoundingClientRect().bottom > t.bottom + 1) out.push({ kind: 'topbar-wrapped', el: name(k), detail: Math.round(k.getBoundingClientRect().bottom - t.bottom) }); }

  // Content spilling out of the card or tile that holds it.
  for (const e of document.querySelectorAll('.card *, .glass *, .home-row *, .stat-tile *, .inst-tile *, .banner *')) {
    if (skip(e) || !vis(e) || !e.childNodes.length || ![...e.childNodes].some((n) => n.nodeType === 3 && n.textContent.trim())) continue;
    const box = e.closest('.home-row, .stat-tile, .inst-tile, .card, .glass, .banner'); if (!box || box === e) continue;
    const r = e.getBoundingClientRect(), b = box.getBoundingClientRect();
    if (r.left < b.left - 1 || r.right > b.right + 1) out.push({ kind: 'spills-out', el: name(e), detail: Math.round(Math.max(b.left - r.left, r.right - b.right)), text: e.textContent.trim().slice(0, 30) });
  }

  // The Launch control must be on screen without scrolling on Home.
  const play = document.querySelector('.btn-play');
  if (play && vis(play) && play.getBoundingClientRect().bottom > innerHeight + 1) out.push({ kind: 'launch-below-fold', detail: Math.round(play.getBoundingClientRect().bottom - innerHeight) });

  // Unresolved text and broken images.
  const text = document.body.innerText;
  const raw = [...new Set(text.match(/\b(undefined|NaN|\[object Object\])\b/g) || [])];
  if (raw.length) out.push({ kind: 'raw-value', detail: raw.join(',') });
  const broken = [...document.images].filter((i) => i.complete && !i.naturalWidth && i.getAttribute('src')).length;
  if (broken) out.push({ kind: 'broken-image', detail: broken });
  return out;
}"""


def serve():
    proc = subprocess.Popen([sys.executable, "-c", SERVE, str(ROOT)], stdout=subprocess.PIPE, text=True)
    return proc, proc.stdout.readline().strip()


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--layouts", default=",".join(LAYOUTS))
    ap.add_argument("--themes", default=",".join(THEMES))
    ap.add_argument("--widths", default="900,1280")
    ap.add_argument("--navs", default="")
    ap.add_argument("--routes", default="|".join(ROUTES))
    ap.add_argument("--shots", default="")
    ap.add_argument("--height", type=int, default=820)
    ap.add_argument("--app-version", default="", help="report this app version (e.g. 1.0.8) so release cards show a real date and notes")
    ap.add_argument("--query", default="", help="extra URL parameters, e.g. \"density=compact&radius=4&surface=solid\" (what picking a layout applies)")
    ap.add_argument("--out", default="/tmp/layout_audit.json")
    args = ap.parse_args()
    from playwright.sync_api import sync_playwright
    layouts, themes = args.layouts.split(","), args.themes.split(",")
    widths = [int(w) for w in args.widths.split(",")]
    navs = [n for n in args.navs.split(",") if n] or [""]
    routes = args.routes.split("|") if "|" in args.routes else args.routes.split(",")
    shots = Path(args.shots) if args.shots else None
    if shots:
        shots.mkdir(parents=True, exist_ok=True)
    proc, base = serve()
    findings, runs, started = [], 0, time.time()
    found_skeleton = []
    try:
        with sync_playwright() as p:
            browser = p.chromium.launch()
            for layout in layouts:
                for theme in themes:
                    for nav in navs:
                        for width in widths:
                            ctx = browser.new_context(viewport={"width": width, "height": args.height}, reduced_motion="reduce")
                            page = ctx.new_page()
                            if args.app_version:
                                page.route("**/js/mock.js", lambda r: r.fulfill(response=r.fetch(), body=r.fetch().text().replace("0.1.0-mock", args.app_version)))
                            errs = []
                            page.on("pageerror", lambda e: errs.append(str(e)))
                            page.on("console", lambda m: errs.append(m.text) if m.type == "error" else None)
                            query = f"{BASE}&layout={layout}&theme={theme}" + (f"&nav={nav}" if nav else "") + (f"&{args.query}" if args.query else "")
                            for route in routes:
                                try:
                                    page.goto("about:blank")
                                    page.goto(f"{base}/?{query}{route}")
                                    page.wait_for_selector(".page", timeout=10000)
                                    try:   # probe real content, never the loading skeletons
                                        page.wait_for_function("!document.querySelector('#view .skeleton, #view [aria-busy=\"true\"]')", timeout=8000)
                                    except Exception:  # noqa: BLE001
                                        found_skeleton.append((layout, theme, width, route))
                                    page.evaluate("document.fonts.ready")
                                    page.wait_for_timeout(500)
                                    found = page.evaluate(PROBE)
                                except Exception as e:  # noqa: BLE001
                                    found = [{"kind": "load-failed", "detail": str(e)[:120]}]
                                for f in found:
                                    f.update(layout=layout, theme=theme, nav=nav or "default", width=width, route=route)
                                    findings.append(f)
                                if shots:
                                    tag = route.strip("#/").replace("/", "_").replace("?", "_").replace("=", "-").replace("&", "_") or "home"
                                    page.screenshot(full_page=True, path=shots / f"{layout}__{theme}__{nav or 'default'}__{width}__{tag}.png")
                                runs += 1
                            for e in errs:
                                findings.append(dict(kind="console-error", detail=e[:140], layout=layout, theme=theme, nav=nav or "default", width=width, route="*"))
                            ctx.close()
                    Path(args.out).write_text(json.dumps({"runs": runs, "seconds": round(time.time() - started), "findings": findings}, indent=1))
                    print(f"{layout:11s} {theme:13s} done  runs={runs} findings={len(findings)}", flush=True)
            browser.close()
    finally:
        proc.terminate()
    seen = set()
    for f in findings:
        key = (f["kind"], f.get("el"), f.get("detail"), f["layout"], f["theme"], f["route"])
        if key in seen:
            continue
        seen.add(key)
        print("FINDING", json.dumps(f))
    print(f"{len(found_skeleton)} renders still showed skeletons after 8s")
    print(f"{runs} renders, {len(findings)} findings")
    return 1 if findings else 0


if __name__ == "__main__":
    sys.exit(main())
