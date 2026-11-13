"""UI bug bash and QA checks against the real UIServer (so the CSP applies) in mock mode. Dev only: playwright.

    python tools/ui_qa.py crawl  [tree] [--out x.json]   every page, tab and Settings section: 900/1100/1400 in Dark,
                                                         1100 in the other themes, pseudo-locale (+40% text) at 900/1100
    python tools/ui_qa.py motion [tree]                  running animations and rAF rate per page in normal, OS reduced,
                                                         in-app reduced and Lite; animated properties; navigation spam
    python tools/ui_qa.py monkey [tree] [--seed N]       clicks 14 random controls per page, records errors and dialogs
                                                         Esc cannot close
    python tools/ui_qa.py shots  [tree] --route /settings?section=layout --out dir   PNGs: 900/1100/1400 x dark, light, Lite x VortexMC, XMCL layouts
    python tools/ui_qa.py axe    [tree] --axe path/to/axe.min.js   axe-core (wcag2a/aa, 21, 22aa, best-practice) on
                                                         10 pages in 4 themes; axe is not vendored: npm i axe-core in a
                                                         scratch folder

[tree] defaults to this checkout and can be any VortexMC tree, which is how P9 got its before/after numbers.
Each command prints JSON and exits 1 when it found something. Results are listed in docs/UI_MIGRATION.md > P9.
"""
from __future__ import annotations

import argparse
import json
import random
import subprocess
import sys
from collections import Counter
from contextlib import contextmanager
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
SERVE = """
import sys, time
sys.path.insert(0, sys.argv[1])
from pathlib import Path
from vortexmc.core.uiserver import UIServer
print(UIServer(Path(sys.argv[1]) / 'vortexmc/ui').start(), flush=True)
time.sleep(3600)
"""
SECTIONS = ("appearance", "presets", "layout", "background", "home", "skin", "motion", "java", "downloads",
            "launcher", "updates", "storage", "setup", "about", "data", "diagnostics")
PAGES = ("/", "/instances", "/discover", "/accounts", "/horizon", "/settings", "/security", "/trash", "/skin")
INSTANCE_TABS = ("overview", "mods", "content", "worlds", "console", "logs", "screenshots", "backups", "settings", "health", "performance")
PROBE = r"""() => {
  const de = document.documentElement, v = document.getElementById('view'), text = document.body.innerText, W = innerWidth;
  const out = { hscroll: de.scrollWidth - de.clientWidth, view_scroll: v ? v.scrollWidth - v.clientWidth : 0 };
  out.raw_values = [...new Set(text.match(/\b(undefined|NaN|\[object Object\]|null)\b/g) || [])];
  out.raw_keys = [...new Set((text.match(/\b[a-z_]+\.[a-z_]{3,}[a-z0-9_]*\b/g) || []).filter((k) => /_/.test(k)
    && !/\.(jar|zip|png|json|txt|log|dat|mrpack|hnmod|hmod|hpack|hshader|exe|properties|toml)$/.test(k)))].slice(0, 5);
  out.broken_images = [...document.images].filter((i) => i.complete && !i.naturalWidth && i.getAttribute('src')).length;
  const off = [];
  for (const el of document.querySelectorAll('#view *')) {
    if (el.closest('.sr-only, [hidden], svg, canvas, .tabs, .scene-clip')) continue;   // tab rows scroll; the hero bleeds
    const r = el.getBoundingClientRect();
    if (r.width && r.height && r.right > W + 1 && getComputedStyle(el).position !== 'fixed') off.push(String(el.className).slice(0, 40));
  }
  out.off_screen = [...new Set(off)].slice(0, 6);
  return out;
}"""
RUNNING = """() => document.getAnimations().filter((a) => a.playState === 'running').map((a) => {
  const t = a.effect && a.effect.target; return (a.animationName || a.transitionProperty || 'waapi') + ' ' + (t ? String(t.className).slice(0, 30) : ''); })"""
RAF = """async () => { const real = window.requestAnimationFrame; let n = 0;
  window.requestAnimationFrame = (f) => { n++; return real.call(window, f); };
  await new Promise((r) => setTimeout(r, 1500)); window.requestAnimationFrame = real; return Math.round(n / 1.5); }"""
WATCH = """() => { window.__qaProps = new Set(); const skip = ['offset', 'computedOffset', 'easing', 'composite'];
  const tick = () => { for (const a of document.getAnimations()) for (const f of a.effect.getKeyframes?.() ?? [])
    for (const k of Object.keys(f)) if (!skip.includes(k) && !k.startsWith('--')) window.__qaProps.add(k);
    requestAnimationFrame(tick); }; tick(); }"""
CLICKABLE = """() => [...document.querySelectorAll('#view button, #view [role=tab], #view [role=switch], #view a[href^="#"], #view summary')]
  .filter((e) => { const r = e.getBoundingClientRect(); return r.width && r.height && !e.disabled && !e.closest('[hidden]'); })
  .map((e, i) => { e.dataset.qa = i; return (e.getAttribute('aria-label') || e.textContent || '').trim().slice(0, 40); })"""


@contextmanager
def session(tree: Path):
    from playwright.sync_api import sync_playwright
    server = subprocess.Popen([sys.executable, "-c", SERVE, str(tree)], stdout=subprocess.PIPE, text=True)
    try:
        base = server.stdout.readline().strip()
        with sync_playwright() as p:
            browser = p.chromium.launch()
            yield browser, base
            browser.close()
    finally:
        server.kill()


def open_page(browser, base, query="", width=1100, height=800, **ctx):
    context = browser.new_context(viewport={"width": width, "height": height}, **ctx)
    page = context.new_page()
    errors: list[str] = []
    page.on("pageerror", lambda e: errors.append(f"pageerror: {str(e)[:200]}"))
    page.on("console", lambda m: errors.append(f"console: {m.text[:200]}") if m.type == "error" else None)
    page.on("response", lambda r: errors.append(f"http {r.status}: {r.url[-60:]}") if r.status >= 400 else None)
    page.on("dialog", lambda d: d.dismiss())
    page.goto(f"{base}/index.html?mock=1&seed=1{query}#/")
    page.wait_for_selector("#nav a, #nav button, .xm-rail-item", state="attached", timeout=20000)
    return context, page, errors


def go(page, route, wait=450):
    page.evaluate("(r) => { location.hash = '#' + r; }", route)
    page.wait_for_timeout(wait)


def all_routes(page):
    ids = page.evaluate("(async () => (await window.pywebview.api.list_instances()).data.instances.map((i) => [i.id, i.type, i.loader]))()")
    java = next((i for i, kind, loader in ids if loader and kind != "horizon"), ids[0][0] if ids else "")
    horizon = next((i for i, kind, _ in ids if kind == "horizon"), None)
    out = [*PAGES, f"/packs?id={java}", *[f"/settings?section={s}" for s in SECTIONS], *[f"/instance?id={java}&tab={t}" for t in INSTANCE_TABS]]
    return out + ([f"/instance?id={horizon}&tab={t}" for t in ("overview", "mods", "screenshots", "settings", "console")] if horizon else [])


def crawl(tree: Path) -> dict:
    found = []
    runs = [("dark", w, "") for w in (900, 1100, 1400)] + [(t, 1100, "") for t in ("light", "amoled", "glass-dark", "glass-light", "high-contrast")]
    runs += [("dark", 1100, "&pseudo=1"), ("dark", 900, "&pseudo=1"), ("glass-dark", 1100, "&transparency=reduced"), ("dark", 1100, "&lite=1")]
    with session(tree) as (browser, base):
        for theme, width, extra in runs:
            context, page, errors = open_page(browser, base, f"&theme={theme}{extra}", width, reduced_motion="reduce")
            for route in all_routes(page):
                errors.clear()
                go(page, route)
                row = page.evaluate(PROBE)
                row["errors"] = sorted(set(errors))[:6]
                if any(v for k, v in row.items()):
                    found.append({"run": f"{theme} {width}{extra}", "route": route, **{k: v for k, v in row.items() if v}})
            context.close()
    return {"problems": found}


def motion(tree: Path) -> dict:
    out: dict = {}
    modes = [("normal", {}, ""), ("os-reduced", {"reduced_motion": "reduce"}, ""), ("app-reduced", {}, "&motion=reduced"), ("lite", {}, "&lite=1")]
    with session(tree) as (browser, base):
        for label, ctx, query in modes:
            context, page, errors = open_page(browser, base, query, 1280, **ctx)
            page.wait_for_timeout(1500)
            if label == "normal":
                page.evaluate(WATCH)
            rows = {}
            for route in PAGES[:-1] + ("/instance?id=seed-1&tab=mods",):
                go(page, route, 1300)
                rows[route] = {"running": page.evaluate(RUNNING), "raf_per_s": page.evaluate(RAF)}
            out[label] = rows
            if label == "normal":
                out["animated_properties"] = sorted(page.evaluate("[...window.__qaProps]"))
                for i in range(30):
                    go(page, PAGES[i % 8], 35)
                go(page, "/discover", 1800)
                out["after_navigation_spam"] = page.evaluate("""() => { const v = document.getElementById('view'), p = v.firstElementChild;
                  return { children: v.children.length, busy: v.hasAttribute('aria-busy'), opacity: getComputedStyle(p).opacity, transform: getComputedStyle(p).transform }; }""")
            out[f"{label}_errors"] = errors[:6]
            context.close()
    bad = [p for p in out["animated_properties"] if p not in ("transform", "opacity", "translate", "scale", "rotate")]
    still = {m: {r: v["running"] for r, v in out[m].items() if v["running"] or v["raf_per_s"]} for m in ("os-reduced", "app-reduced", "lite")}
    return {"problems": bad + [s for s in still.values() if s], "detail": out}


def monkey(tree: Path, seed: int) -> dict:
    rng = random.Random(seed)
    found: dict[str, str] = {}
    clicks = 0
    routes = [*PAGES, *[f"/settings?section={s}" for s in SECTIONS[::2]], *[f"/instance?id=seed-1&tab={t}" for t in INSTANCE_TABS[::2]],
              "/instance?id=seed-9", "/instance?id=seed-10&tab=mods"]
    with session(tree) as (browser, base):
        context, page, errors = open_page(browser, base, reduced_motion="reduce")
        for route in routes:
            go(page, route, 400)
            labels = page.evaluate(CLICKABLE)
            for i in rng.sample(range(len(labels)), min(14, len(labels))):
                if any(w in labels[i].lower() for w in ("quit", "restart", "relaunch")):
                    continue
                go(page, route, 150)
                page.evaluate(CLICKABLE)
                errors.clear()
                try:
                    page.locator(f'[data-qa="{i}"]').first.click(timeout=700, no_wait_after=True)
                    clicks += 1
                except Exception:   # noqa: BLE001, S112 - a control that moved or vanished is not a finding
                    continue
                page.wait_for_timeout(160)
                for _ in range(2):
                    page.keyboard.press("Escape")
                    page.wait_for_timeout(90)
                if page.evaluate("document.querySelectorAll('dialog[open]').length"):
                    found[f"Esc left a dialog open: {route} > {labels[i]}"] = route
                    page.evaluate("document.querySelectorAll('dialog[open]').forEach((d) => d.close())")
                for e in errors:
                    found.setdefault(e, f"{route} > {labels[i]}")
        context.close()
    return {"problems": [f"{k} ({v})" for k, v in found.items()], "clicks": clicks}


def axe(tree: Path, axe_js: str) -> dict:
    by_rule: Counter = Counter()
    examples: dict[str, list] = {}
    with session(tree) as (browser, base):
        for theme in ("dark", "light", "high-contrast", "glass-dark"):
            context, page, _ = open_page(browser, base, f"&theme={theme}", 1280, reduced_motion="reduce", bypass_csp=True)
            page.add_script_tag(path=axe_js)
            first = page.evaluate("(async () => (await window.pywebview.api.list_instances()).data.instances[0]?.id)()")
            for route in [*PAGES[:-1], f"/instance?id={first}", f"/instance?id={first}&tab=mods"]:
                go(page, route, 900)
                res = page.evaluate("axe.run(document, {runOnly: ['wcag2a', 'wcag2aa', 'wcag21a', 'wcag21aa', 'wcag22aa', 'best-practice']})")
                for v in res["violations"]:
                    by_rule[v["id"]] += len(v["nodes"])
                    examples.setdefault(v["id"], [theme, route, v["nodes"][0]["target"], v["nodes"][0].get("failureSummary", "")[:200]])
            context.close()
    return {"problems": [f"{k}: {n} nodes" for k, n in by_rule.items()], "examples": examples}


def shots(tree: Path, route: str, out: Path) -> dict:
    """One page at 900/1100/1400 in dark, light and Lite, under the VortexMC and XMCL layouts, as PNGs in `out`."""
    out.mkdir(parents=True, exist_ok=True)
    runs = [("dark", ""), ("light", ""), ("dark", "&lite=1")]
    with session(tree) as (browser, base):
        for layout in ("vortex", "xmcllayout"):
            for theme, extra in runs:
                for width in (900, 1100, 1400):
                    context, page, _ = open_page(browser, base, f"&theme={theme}&layout={layout}{extra}", width, 900, reduced_motion="reduce")
                    go(page, route, 700)
                    page.screenshot(path=str(out / f"{layout}-{theme}{'-lite' if extra else ''}-{width}.png"))
                    context.close()
    return {"problems": [], "files": len(list(out.glob("*.png")))}


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    ap.add_argument("command", choices=("crawl", "motion", "monkey", "axe", "shots"))
    ap.add_argument("tree", nargs="?", default=str(ROOT))
    ap.add_argument("--out")
    ap.add_argument("--seed", type=int, default=1)
    ap.add_argument("--axe")
    ap.add_argument("--route", default="/settings?section=layout")
    a = ap.parse_args()
    tree = Path(a.tree).resolve()
    if a.command == "axe" and not a.axe:
        ap.error("axe needs --axe path/to/axe.min.js")
    result = {"crawl": lambda: crawl(tree), "motion": lambda: motion(tree), "monkey": lambda: monkey(tree, a.seed),
              "axe": lambda: axe(tree, a.axe), "shots": lambda: shots(tree, a.route, Path(a.out or "ui_qa_out/shots"))}[a.command]()
    text = json.dumps(result, indent=1)
    print(text)
    if a.out and a.command != "shots":
        Path(a.out).write_text(text, encoding="utf-8")
    return 1 if result["problems"] else 0


if __name__ == "__main__":
    sys.exit(main())
