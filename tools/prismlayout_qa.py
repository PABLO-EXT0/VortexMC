"""Screenshots of Prism Layout for review: each window at 900/1100/1400 with the layout's own look, and a side-by-side with
the reference screenshot where docs/layouts/prism/reference has one. Dev only: playwright and Pillow.

    python tools/prismlayout_qa.py [window ...]      windows: see WINDOWS; default all. Output: ui_qa_out/prismlayout/
"""
from __future__ import annotations

import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT))
OUT = ROOT / "ui_qa_out" / "prismlayout"
REF = ROOT / "docs" / "layouts" / "prism" / "reference"
# The mock backend starts with VortexMC's look, so the layout's look is applied the way the picker does it.
LOOK = """(async () => { const { REGISTRY } = await import('./js/layouts/registry.js'); const { commit } = await import('./js/theme.js');
  const l = REGISTRY.find((e) => e.id === 'prismlayout'); commit({ nav: l.nav, density: l.density, preset_id: '', ...l.look }); })()"""
ADD = "document.querySelector('.pl-tool[data-key=\"add\"]').click()"
# name: (route, steps run in the page before the shot, reference file or None)
WINDOWS = {
    "main": ("#/instances", [], "Home.png"),
    "main-context-menu": ("#/instances", ["document.querySelector('.pl-tile').dispatchEvent(new MouseEvent('contextmenu', { bubbles: true, clientX: 80, clientY: 130 }))"], "Right_click_instance.png"),
    **{f"instance-{tab}": (f"#/instance?id=seed-1&tab={tab}", [], None) for tab in
       ("console", "version", "mods", "resourcepacks", "shaderpacks", "notes", "worlds", "servers", "screenshots", "settings", "overview", "health", "modpack", "performance")},
    "addinstance-custom": ("#/instances", [ADD], "Create_Instance.png"),
    "addinstance-import": ("#/instances", [ADD, "document.querySelector('[data-key=\"new-import\"]').click()"], "Import.png"),
    "addinstance-modrinth": ("#/instances", [ADD, "document.querySelector('[data-key=\"new-modrinth\"]').click()"], "Modrinth_modpacks.png"),
    "download-mods": ("#/instance?id=seed-1&tab=mods", ["document.querySelector('[data-key=\"download\"]').click()"], None),
    "menubar": ("#/instances", ["import('./js/layouts/prismlayout/state.js').then((m) => m.saveState({ menubar: true, statusbar_hidden: true }))"], None),
    "news": ("#/instances", ["document.querySelector('[data-key=\"more-news\"]').click()"], None),
    "addinstance-more": ("#/instances", [ADD, "document.querySelector('[data-key=\"new-more\"]').click()"], None),
    "settings-general": ("#/settings?section=general", [], "Settings.png"),
    "settings-java": ("#/settings?section=prism-java", [], None),
    "settings-vortex-look": ("#/settings?section=appearance", [], None),
    "accounts": ("#/accounts", [], None),
    "main-folders": ("#/instances", ["document.querySelector('.pl-tool[data-key=\"folders\"]').click()"], "Folders_Tab.png"),
}


def main(names):
    from PIL import Image
    from playwright.sync_api import sync_playwright
    from vortexmc.core.paths import ui_dir
    from vortexmc.core.uiserver import UIServer
    OUT.mkdir(parents=True, exist_ok=True)
    server = UIServer(ui_dir())
    base = server.start()
    problems = []
    with sync_playwright() as p:
        browser = p.chromium.launch()
        for name in names:
            route, steps, ref = WINDOWS[name]
            for width in (900, 1100, 1400):
                page = browser.new_page(viewport={"width": width, "height": 760})
                page.on("console", lambda m, n=name: problems.append((n, m.text)) if m.type == "error" else None)
                page.on("pageerror", lambda e, n=name: problems.append((n, str(e))))
                page.goto(f"{base}/index.dev.html?mock=1&seed=1&servers=seed&skin=0&layout=prismlayout{route}")
                page.wait_for_selector(".pl-toolbar", timeout=10000)      # the shell is mounted, so the config is loaded
                page.wait_for_timeout(600)
                page.evaluate(LOOK)
                page.wait_for_timeout(700)
                for step in steps:
                    page.evaluate(step)
                    page.wait_for_timeout(500)
                shot = OUT / f"{name}-{width}.png"
                page.screenshot(path=str(shot))
                page.close()
            if ref and (REF / ref).exists():      # ours at 1400 above the reference, both at the reference's width
                ours, theirs = Image.open(OUT / f"{name}-1400.png").convert("RGB"), Image.open(REF / ref).convert("RGB")
                ours = ours.resize((theirs.width, round(ours.height * theirs.width / ours.width)))
                both = Image.new("RGB", (theirs.width, ours.height + theirs.height + 8), "white")
                both.paste(ours, (0, 0)); both.paste(theirs, (0, ours.height + 8))
                both.save(OUT / f"{name}-vs-reference.png")
        browser.close()
    server.stop()
    print(f"{len(names) * 3} screenshots in {OUT}; page errors: {problems}")
    return 1 if problems else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:] or list(WINDOWS)))
