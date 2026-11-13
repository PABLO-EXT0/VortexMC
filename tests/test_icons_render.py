"""Settings > Interface cards and the Create Game loader tiles must carry an icon, and every icon in them must exist in the
sprite (a name missing from assets/icons.svg draws an empty box)."""
import re

from vortexmc.core.paths import ui_dir

from prismfx import base, browser, open_page as _open  # noqa: F401

SPRITE = set(re.findall(r'<symbol[^>]*\bid="([^"]+)"', (ui_dir() / "assets" / "icons.svg").read_text(encoding="utf-8")))
ICONS = "(sel) => [...document.querySelectorAll(sel)].map((el) => ({ text: el.textContent.trim(), icons: [...el.querySelectorAll('svg.icon use')].map((u) => (u.getAttribute('href') || '').split('#')[1] || '') }))"


def check(rows, expect):
    assert len(rows) >= len(expect), rows
    assert all(r["text"].startswith(e) for r, e in zip(rows, expect)), rows
    for r in rows:
        assert r["icons"], f"no icon on {r['text'][:30]!r}"
        for name in r["icons"]:
            assert name in SPRITE, f"icon {name!r} on {r['text'][:30]!r} is not in assets/icons.svg"


def test_the_app_layout_cards_have_icons(browser, base):
    page, problems = _open(browser, base, "#/settings?section=layout", query="layout=vortex")
    page.wait_for_selector(".choice-title")
    check(page.evaluate(ICONS, ".choice-title"), ["VortexMC", "Prism Layout", "XMCL layout"])
    page.context.close()
    assert problems == []


def test_the_loader_tiles_in_create_game_have_icons(browser, base):
    page, problems = _open(browser, base, "", query="layout=xmcllayout")
    page.locator('.xm-rail-item[data-key="add"]').click()
    page.wait_for_selector('.xm-create input[name="loader"]', state="attached")
    check(page.evaluate(ICONS, '.xm-create .segmented:has(input[name="loader"]) .segment'), ["None", "Fabric", "Quilt", "Forge", "NeoForge"])
    page.context.close()
    assert problems == []
