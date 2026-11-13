"""Screenshots of XMCL layout for review: each screen at 900/1100/1400 with the layout's own look, plus one at the size of
its reference screenshot (docs/layouts/xmcl/reference) placed above that reference. Dev only: playwright and Pillow.

    python tools/xmcllayout_qa.py [screen ...] [--query a=b]     screens: see SCREENS; default all. Output: ui_qa_out/xmcllayout/
"""
from __future__ import annotations

import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT))
OUT = ROOT / "ui_qa_out" / "xmcllayout"
REF = ROOT / "docs" / "layouts" / "xmcl" / "reference"
# The mock backend starts with VortexMC's look, so the layout's look is applied the way the picker does it.
LOOK = """(async () => { const { REGISTRY } = await import('./js/layouts/registry.js'); const { commit } = await import('./js/theme.js');
  const l = REGISTRY.find((e) => e.id === 'xmcllayout'); commit({ nav: l.nav, density: l.density, preset_id: '', ...l.look }); })()"""
# name: (route, extra query, steps run in the page before the shot, reference file or None)
SCREENS = {
    "home": ("#/", "", [], None),
    "home-empty": ("#/", "&seed=0", [], "Home.png"),
    "task-manager": ("#/settings", "", ["import('./js/api.js').then(async (m) => { await m.api.start_demo_task(60); await m.api.start_demo_task(1); await m.api.install_java(21); })", "new Promise((r) => setTimeout(r, 2500))",
                     "document.querySelector('.xm-sys-btn[data-key=\"tasks\"]').click()"], "TaskManager.png"),
    "create-game": ("#/discover", "", ["document.querySelector('.xm-rail-item[data-key=\"add\"]').click()", "new Promise((r) => setTimeout(r, 1200))"], "Createinstance.png"),
    "instance": ("#/instance?id=seed-1", "", [], "InstancecTopMenu.png"),
    "instance-settings": ("#/instance?id=seed-1&tab=settings", "", [], "InstanceSettings.png"),
    "instance-mods": ("#/instance?id=seed-1&tab=mods", "", [], None),
    "instances": ("#/instances", "", [], None),
    "discover": ("#/discover", "", [], "ModpackMarket.png"),
    "discover-versions": ("#/discover", "", ["document.querySelector('.content-card .content-actions .btn-icon, .content-card .content-title').click()", "new Promise((r) => setTimeout(r, 900))"], "Modpackinstallpage2.png"),
    "settings": ("#/settings?section=launcher", "", [], "Settingsmenu.png"),
    "accounts": ("#/accounts", "", [], None),
    "packs": ("#/packs?id=seed-1", "", [], None),
}


def shoot(browser, base, name, size, problems, query=""):
    route, extra, steps, _ = SCREENS[name]
    page = browser.new_page(viewport={"width": size[0], "height": size[1]})
    page.on("console", lambda m: problems.append((name, m.text)) if m.type == "error" else None)
    page.on("pageerror", lambda e: problems.append((name, str(e))))
    page.goto(f"{base}/index.dev.html?mock=1&servers=seed&layout=xmcllayout{extra or "&seed=1"}{query}{route}")
    page.wait_for_selector(".xm-rail", timeout=10000)      # the shell is mounted, so the config is loaded
    page.wait_for_timeout(600)
    page.evaluate(LOOK)
    page.wait_for_timeout(900)
    for step in steps:
        page.evaluate(step)
        page.wait_for_timeout(500)
    shot = OUT / f"{name}-{size[0]}.png"
    page.screenshot(path=str(shot))
    page.close()
    return shot


def main(args):
    from PIL import Image
    from playwright.sync_api import sync_playwright
    from vortexmc.core.paths import ui_dir
    from vortexmc.core.uiserver import UIServer
    query = "".join(f"&{a}" for a in args if "=" in a)
    names = [a for a in args if "=" not in a] or list(SCREENS)
    OUT.mkdir(parents=True, exist_ok=True)
    server = UIServer(ui_dir())
    base = server.start()
    problems = []
    with sync_playwright() as p:
        browser = p.chromium.launch()
        for name in names:
            for width in (900, 1100, 1400):
                shoot(browser, base, name, (width, 760), problems, query)
            ref = SCREENS[name][3]
            if ref and (REF / ref).exists():      # ours at the reference's own window size, above the reference
                theirs = Image.open(REF / ref).convert("RGB")
                ours = Image.open(shoot(browser, base, name, theirs.size, problems, query)).convert("RGB")
                both = Image.new("RGB", (theirs.width, ours.height + theirs.height + 8), "white")
                both.paste(ours, (0, 0)); both.paste(theirs, (0, ours.height + 8))
                both.save(OUT / f"{name}-vs-reference.png")
        browser.close()
    server.stop()
    print(f"screenshots in {OUT}; page errors: {problems}")
    return 1 if problems else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
