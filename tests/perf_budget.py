"""M18 performance budget. Manual: python tests/perf_budget.py [tree] [--json out.json]

Backend: a fresh interpreter imports the app, builds the context and Api and starts the UI server, 5 times.
Front end: headless Chromium against the real UIServer in mock mode (no splash), 5 cold contexts.
Long lists: mock.js is rewritten on the fly so any tree gets 600 mods, 5000 console lines and a 150 ms search.
pywebview itself is not part of these numbers (no GUI backend on the test machine).
"""
from __future__ import annotations

import json
import statistics
import subprocess
import sys
import tempfile
from pathlib import Path

BACKEND = r"""
import sys, time, json, resource, tempfile
t0 = time.perf_counter()
sys.path.insert(0, sys.argv[1])
from pathlib import Path
from vortexmc.api import Api
from vortexmc.core.context import AppContext
from vortexmc.core.paths import ui_dir
from vortexmc.core.uiserver import UIServer
imported = time.perf_counter()
ctx = AppContext.create(Path(tempfile.mkdtemp(dir=sys.argv[2])))
api = Api(ctx)
server = UIServer(ui_dir()); server.start()
ready = time.perf_counter()
if hasattr(api, "_app"):
    time.sleep(float(sys.argv[3]))
rss = int(open("/proc/self/statm").read().split()[1]) * resource.getpagesize() / 1048576
print(json.dumps({"import_ms": (imported - t0) * 1000, "ready_ms": (ready - t0) * 1000, "rss_mb": rss}), flush=True)
server.stop()
import os; os._exit(0)
"""
SERVE = r"""
import sys, time
sys.path.insert(0, sys.argv[1])
from pathlib import Path
from vortexmc.core.uiserver import UIServer
print(UIServer(Path(sys.argv[1]) / "vortexmc/ui").start(), flush=True)
time.sleep(600)
"""
BIG = """
const __big = (m) => { const base = m.mods?.[0] ?? {}; return { ...m, mods: Array.from({ length: 600 }, (_, i) => ({ ...base, title: 'Mod ' + i, file: 'mod-' + i + '.jar', path: 'mods/mod-' + i + '.jar', mod_id: 'mod' + i, enabled: true, tracked: false })) }; };
"""


def median(values):
    return round(statistics.median(values), 1)


def rewrite_mock(text: str) -> str:
    text = text.replace("list_mods: (id) => { try { return ok(mockMods.list(findInstance(id)));",
                        "list_mods: (id) => { try { return ok(__big(mockMods.list(findInstance(id))));")
    text = text.replace("search_content: (p) => ok(mockSearch(p)),",
                        "search_content: (p) => new Promise((r) => setTimeout(() => r(ok(mockSearch(p))), 150)),")
    text = text.replace("get_console: (", "get_console: (...a) => ok(Array.from({ length: 5000 }, (_, i) => ({ seq: i + 1, level: 'INFO', text: '[main/INFO]: line ' + i }))), __unused_console: (")
    return text.replace("const UI_DEFAULTS", BIG + "const UI_DEFAULTS", 1)


def backend(tree: Path, runs: int = 5) -> dict:
    with tempfile.TemporaryDirectory() as tmp:
        out = [json.loads(subprocess.run([sys.executable, "-c", BACKEND, str(tree), tmp, "0"], capture_output=True, text=True, check=True).stdout) for _ in range(runs)]
        idle = json.loads(subprocess.run([sys.executable, "-c", BACKEND, str(tree), tmp, "2"], capture_output=True, text=True, check=True).stdout)
    return {"import_ms": median([x["import_ms"] for x in out]), "ready_ms": median([x["ready_ms"] for x in out]), "idle_rss_mb": round(idle["rss_mb"], 1)}


SWITCH = """async (path) => {
  const view = document.getElementById('view');
  const live = () => view.querySelector(':scope > .page:not(.page-ghost)');   // a retired page lingers as a ghost while it animates out
  const before = live();
  const t0 = performance.now();
  location.hash = '#' + path;
  await new Promise((done) => {
    const check = () => {
      if (live() && live() !== before && !view.hasAttribute('aria-busy')) return done();
      requestAnimationFrame(check);
    };
    check();
  });
  return performance.now() - t0;
}"""
SCROLL = """async (selector) => {
  const el = selector === '#view' ? document.getElementById('view') : document.querySelector(selector);
  const frames = [];
  let last = performance.now();
  const end = last + 2500;
  const dom = document.querySelectorAll('*').length;
  await new Promise((done) => {
    const step = (t) => {
      const now = performance.now();
      frames.push(now - last); last = now;
      el.scrollTop += 37;
      if (el.scrollTop + el.clientHeight >= el.scrollHeight - 1) el.scrollTop = 0;
      if (now < end) requestAnimationFrame(step); else done();
    };
    requestAnimationFrame(step);
  });
  frames.shift();
  frames.sort((a, b) => a - b);
  return { fps: 1000 / (frames.reduce((a, b) => a + b, 0) / frames.length), p95: frames[Math.floor(frames.length * .95)], worst: frames.at(-1), dom };
}"""
SEARCH = """async (word) => {
  const input = document.querySelector('.content-grid') && document.querySelector('input[type=search]');
  const grid = document.querySelector('.content-grid');
  const seen = new Promise((done) => {
    const mo = new MutationObserver(() => { if (!grid.querySelector('.skeleton') && !grid.classList.contains('is-stale') && grid.children.length) { mo.disconnect(); done(performance.now()); } });
    mo.observe(grid, { childList: true, attributes: true });
  });
  const set = Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value').set;
  set.call(input, word); input.dispatchEvent(new Event('input', { bubbles: true }));
  const t0 = performance.now();
  return (await seen) - t0;
}"""


def frontend(tree: Path) -> dict:
    from playwright.sync_api import sync_playwright
    server = subprocess.Popen([sys.executable, "-c", SERVE, str(tree)], stdout=subprocess.PIPE, text=True)
    base = server.stdout.readline().strip()
    url = f"{base}/index.html?mock=1&seed=1&splash=0"   # the splash holds ~700 ms on purpose; perf_hero.py measures it
    ui = tree / "vortexmc/ui"
    # The long-list scenarios rewrite mock.js, which lives inside a bundle chunk in the shipped page: they run on the sources.
    long_url = url.replace("/index.html", "/index.dev.html") if (ui / "index.dev.html").exists() else url
    mock_text = rewrite_mock((ui / "js/mock.js").read_text(encoding="utf-8"))
    out: dict = {}
    try:
        with sync_playwright() as p:
            browser = p.chromium.launch()
            paint, usable, requests, transfer = [], [], [], []
            for i in range(5):
                ctx = browser.new_context(viewport={"width": 1400, "height": 900}, bypass_csp=True)
                page = ctx.new_page()
                page.goto(url)
                page.wait_for_function("window.__vxMarks", timeout=20000)
                marks = page.evaluate("window.__vxMarks")
                paint.append(marks["first_paint"]); usable.append(marks["interactive"])
                res = page.evaluate("performance.getEntriesByType('resource').map((r) => r.decodedBodySize)")
                requests.append(len(res)); transfer.append(sum(res))
                ctx.close()
            out.update(first_paint_ms=median(paint), usable_ms=median(usable), requests=int(median(requests)), kb=round(median(transfer) / 1024))
            ctx = browser.new_context(viewport={"width": 1400, "height": 900}, bypass_csp=True)
            ctx.route("**/js/mock.js", lambda r: r.fulfill(body=mock_text, content_type="text/javascript"))
            page = ctx.new_page()
            errors = []
            page.on("pageerror", lambda e: errors.append(str(e)))
            page.goto(long_url)
            page.wait_for_function("window.__vxMarks", timeout=20000)
            page.wait_for_timeout(2500)
            cdp = ctx.new_cdp_session(page)
            cdp.send("HeapProfiler.collectGarbage")
            out["js_heap_mb"] = round(cdp.send("Runtime.getHeapUsage")["usedSize"] / 1048576, 1)
            routes = ["/instances", "/discover", "/accounts", "/settings", "/"]
            cold = [page.evaluate(SWITCH, r) for r in routes]
            page.wait_for_timeout(300)
            warm = []
            for _ in range(4):
                for r in routes:
                    warm.append(page.evaluate(SWITCH, r)); page.wait_for_timeout(120)
            warm.sort()
            out.update(switch_cold_ms=median(cold), switch_warm_ms=median(warm), switch_warm_p95_ms=round(warm[int(len(warm) * .95)], 1))
            inst = page.evaluate("(async () => (await window.pywebview.api.list_instances()).data.instances.find((i) => i.loader && i.type !== 'horizon')?.id)()")
            page.evaluate("(id) => { location.hash = '#/instance?id=' + encodeURIComponent(id) + '&tab=mods'; }", inst)
            page.wait_for_selector(".mods-card .mods-head", timeout=15000)
            page.locator(".mods-card").scroll_into_view_if_needed()
            page.wait_for_selector(".mods-list .list-row, .mods-list [data-row]", timeout=15000)
            page.wait_for_timeout(600)
            out["mods_600"] = {k: round(v, 1) for k, v in page.evaluate(SCROLL, "#view").items()}
            out["mods_rows_in_dom"] = page.evaluate("document.querySelectorAll('.mods-list .list-row').length")
            page.get_by_role("tab", name="Console").click()
            page.wait_for_selector(".console")
            page.locator(".console").scroll_into_view_if_needed()
            page.wait_for_timeout(600)
            out["console_5000"] = {k: round(v, 1) for k, v in page.evaluate(SCROLL, ".console").items()}
            page.evaluate("location.hash = '#/discover'")
            page.wait_for_selector(".content-grid .card, .content-grid article, .content-grid > *", timeout=15000)
            page.wait_for_timeout(600)
            times = [page.evaluate(SEARCH, w) for w in ("sodium", "lithium", "ferrite", "entity", "shader")]
            out["discover_ms_150ms_backend"] = median(times)
            out["page_errors"] = errors[:3]
            browser.close()
    finally:
        server.kill()
    return out


def main() -> None:
    args = [a for a in sys.argv[1:] if not a.startswith("--")]
    tree = Path(args[0] if args else Path(__file__).parents[1]).resolve()
    result = {"backend": backend(tree), "frontend": frontend(tree)}
    text = json.dumps(result, indent=1)
    print(text)
    if "--json" in sys.argv:
        Path(sys.argv[sys.argv.index("--json") + 1]).write_text(text, encoding="utf-8")


if __name__ == "__main__":
    main()
