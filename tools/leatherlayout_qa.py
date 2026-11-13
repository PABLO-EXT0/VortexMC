"""Screenshots of Leather layout for review: each screen at 900/1100/1400 (dark), in the light theme and in Lite, plus one at the size of
its reference screenshot (docs/layouts/Leather/Reference) placed beside that reference. Dev only: playwright and Pillow.

    python tools/leatherlayout_qa.py [screen ...] [--query a=b] [--quick]     screens: see SCREENS; default all. Output: ui_qa_out/leatherlayout/
    --quick  only the side-by-side at the reference's own size (no width, light or Lite sweeps)

A screen that is not built yet (a later step of the Crit plan) is reported and skipped, never faked.
"""
from __future__ import annotations

import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT))
OUT = ROOT / "ui_qa_out" / "leatherlayout"
REF = ROOT / "docs" / "layouts" / "Leather" / "Reference"
# The mock backend starts with VortexMC's look, so the layout's look is applied the way the picker does it (plus the accent a shot uses).
LOOK = """(async (accent) => { const { REGISTRY } = await import('./js/layouts/registry.js'); const { commit } = await import('./js/theme.js');
  const l = REGISTRY.find((e) => e.id === 'leatherlayout'); commit({ nav: l.nav, density: l.density, preset_id: '', ...l.look, ...(accent ? { accent } : {}) }); })"""
WHITE = "#e8e8ea"
MENU = "(label) => { const e = [...document.querySelectorAll('.menu-item')].find((x) => x.textContent.includes(label)); e.click(); }"
WAIT = "new Promise((r) => setTimeout(r, 900))"
CARD_MENU = "document.querySelector('.cr-icard .cr-more-btn').click()"
# name: (route, steps run in the page before the shot, reference file or None, accent or None)
SCREENS = {
    "home": ("#/", [], "Home.png", None),
    "home-instance-menu": ("#/", ["document.querySelector('.lr-launch .launch-pick').click()", WAIT], "Home1.png", None),
    "instances-list": ("#/instances", ["document.querySelector('.cr-seg-item[data-value=list]').click()", WAIT], "Instances.png", None),
    "addons": ("#/discover", [WAIT], "Addons.png", None),
    "view-addons": ("#/instances", ["document.querySelector('.cr-seg-item[data-value=list]').click()", WAIT, "document.querySelector('.cr-irow [data-key=addons]').click()", WAIT], "InstanesViewAddons.png", None),
    "accounts": ("#/", ["location.hash = '#/accounts'", WAIT], "AddAccount1.png", None),
    "add-account": ("#/", ["location.hash = '#/accounts'", WAIT, "document.querySelector('.cr-modal-actions .cr-btn').click()", WAIT], "AddAccount2.png", None),
    "instances-grid": ("#/instances", [], None, None),
    "servers": ("#/servers", [WAIT], None, None),
    "horizon": ("#/horizon", [WAIT], None, None),
    "skins": ("#/skin", [WAIT], None, None),
    "settings": ("#/", ["location.hash = '#/settings'", WAIT], None, None),
}


def shoot(browser, base, name, size, problems, query="", theme=None, lite=False):
    route, steps, _, accent = SCREENS[name]
    page = browser.new_page(viewport={"width": size[0], "height": size[1]})
    page.on("console", lambda m: problems.append((name, m.text)) if m.type == "error" else None)
    page.on("pageerror", lambda e: problems.append((name, str(e))))
    page.goto(f"{base}/index.dev.html?mock=1&servers=seed&seed=1&skin=0&layout=leatherlayout{'&lite=1' if lite else ''}{query}{route}")
    page.wait_for_selector(".lr-rail", timeout=10000)      # the shell is mounted, so the config is loaded
    page.wait_for_timeout(600)
    page.evaluate(f"({LOOK})({accent!r})".replace("None", "null"))
    if theme:
        page.evaluate("(theme) => import('./js/theme.js').then((m) => m.commit({ theme, theme_id: theme }))", theme)
    page.wait_for_timeout(900)
    for step in steps:
        page.evaluate(step)
        page.wait_for_timeout(500)
    suffix = f"-{theme}" if theme else "-lite" if lite else ""
    shot = OUT / f"{name}-{size[0]}x{size[1]}{suffix}.png"
    page.screenshot(path=str(shot))
    page.close()
    return shot


def main(args):
    from PIL import Image
    from playwright.sync_api import sync_playwright
    from vortexmc.core.paths import ui_dir
    from vortexmc.core.uiserver import UIServer
    quick = "--quick" in args
    query = "".join(f"&{a}" for a in args if "=" in a)
    names = [a for a in args if "=" not in a and not a.startswith("--")] or list(SCREENS)
    OUT.mkdir(parents=True, exist_ok=True)
    server = UIServer(ui_dir())
    base = server.start()
    problems, skipped = [], []
    with sync_playwright() as p:
        browser = p.chromium.launch()
        for name in names:
            try:
                ref = SCREENS[name][2]
                if ref and (REF / ref).exists():      # ours at the reference's own window size, beside the reference
                    theirs = Image.open(REF / ref).convert("RGB")
                    ours = Image.open(shoot(browser, base, name, theirs.size, problems, query)).convert("RGB")
                    both = Image.new("RGB", (theirs.width + ours.width + 8, max(ours.height, theirs.height)), "white")
                    both.paste(theirs, (0, 0)); both.paste(ours, (theirs.width + 8, 0))
                    both.save(OUT / f"{name}-vs-reference.png")
                if quick:
                    continue
                for width in (900, 1100, 1400):
                    shoot(browser, base, name, (width, 760), problems, query)
                shoot(browser, base, name, (1100, 760), problems, query, theme="light")
                shoot(browser, base, name, (1100, 760), problems, query, lite=True)
            except Exception as e:      # a page of a later step is not there yet
                skipped.append((name, str(e).splitlines()[0][:120]))
        browser.close()
    server.stop()
    print(f"screenshots in {OUT}; page errors: {problems}; skipped: {skipped}")
    return 1 if problems else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
