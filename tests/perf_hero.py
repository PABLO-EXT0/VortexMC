"""Manual measurement (not collected by pytest): python tests/perf_hero.py [outdir]
Start-up marks (cold/warm), idle CPU with the hero visible and hidden, JS heap. Headless Chromium uses software WebGL,
so CPU numbers are pessimistic compared with a real GPU."""
import json
import sys
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from playwright.sync_api import sync_playwright  # noqa: E402

from vortexmc.core.paths import ui_dir  # noqa: E402
from vortexmc.core.uiserver import UIServer  # noqa: E402


def cpu(cdp, seconds=6):
    m0 = {m["name"]: m["value"] for m in cdp.send("Performance.getMetrics")["metrics"]}
    t0 = time.time()
    time.sleep(seconds)
    m1 = {m["name"]: m["value"] for m in cdp.send("Performance.getMetrics")["metrics"]}
    busy = (m1["TaskDuration"] - m0["TaskDuration"]) / (time.time() - t0)
    return round(100 * busy, 1), round(m1["JSHeapUsedSize"] / 1e6, 1)


def main(out):
    server = UIServer(ui_dir())
    base = server.start()
    res = {}
    with sync_playwright() as p:
        b = p.chromium.launch()
        ctx = b.new_context(viewport={"width": 1100, "height": 900})
        for kind in ("cold", "warm"):
            for splash in ("0", "1"):
                page = ctx.new_page()
                page.goto(f"{base}/?mock=1&seed=1&splash={splash}")
                page.wait_for_selector(".scene", timeout=8000)
                page.wait_for_function("window.__vxMarks", timeout=8000)
                res[f"{kind}_splash{splash}"] = page.evaluate("window.__vxMarks")
                page.close()
        page = ctx.new_page()
        page.goto(f"{base}/?mock=1&seed=1")
        page.wait_for_selector(".scene")
        page.wait_for_timeout(2500)
        cdp = ctx.new_cdp_session(page)
        cdp.send("Performance.enable")
        res["idle_cpu_pct_hero_visible"], res["heap_mb_hero"] = cpu(cdp)
        page.goto(f"{base}/?mock=1&seed=1#/instances")
        page.wait_for_timeout(1500)
        res["idle_cpu_pct_hero_hidden"], res["heap_mb_other_page"] = cpu(cdp)
        page.goto(f"{base}/?mock=1&seed=1&lite=1")
        page.wait_for_timeout(2000)
        res["idle_cpu_pct_lite"], res["heap_mb_lite"] = cpu(cdp)
        b.close()
    server.stop()
    print(json.dumps(res, indent=2))
    Path(out).mkdir(parents=True, exist_ok=True)
    (Path(out) / "perf_hero.json").write_text(json.dumps(res, indent=2))


if __name__ == "__main__":
    main(sys.argv[1] if len(sys.argv) > 1 else "perf_out")
