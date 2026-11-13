"""XMCL layout's pages (js/layouts/xmcllayout/): the instance page is VortexMC's, dressed as XMCL's, with every tab kept."""
from prismfx import VISIBLE, base, browser, open_page as _open  # noqa: F401
from vortexmc.core.config import LAYOUTS

FITS = "document.documentElement.scrollWidth <= innerWidth && (() => { const v = document.getElementById('view'); return v.scrollWidth <= v.clientWidth; })()"
TAB = "document.querySelector('.inst-tabs .tab[aria-selected=\"true\"]').dataset.key"


def open_page(browser, base, route="", query="", **kw):
    return _open(browser, base, route, query=f"layout=xmcllayout&{query}", **kw)


def test_instance_page_has_xmcls_title_strip_buttons_and_launch_pill(browser, base):
    page, problems = open_page(browser, base, "#/instance?id=seed-1")
    assert page.locator(".xm-instance .inst-name").inner_text() == "Fabric Daily"
    assert page.evaluate("parseFloat(getComputedStyle(document.querySelector('.xm-instance .inst-name')).fontSize)") == 40
    assert page.locator(".xm-meta .xm-overline").all_inner_texts() == ["VERSION", "MOD LOADER", "TIME PLAYED", "LAST PLAYED"]
    assert page.locator(".xm-head-btn").evaluate_all("(els) => els.map((e) => e.dataset.key)") == ["screenshots", "log", "folder", "share"]
    assert page.locator(".xm-launch .btn-play").count() == 1 and page.locator(".inst-plate-acts > .btn-icon").count() == 1      # Play and VortexMC's "more" menu are still there
    assert page.locator(".xm-instance .btn-play").count() == 1 and "Launch" in page.locator(".xm-launch .btn-play").inner_text()      # one button, XMCL's word
    corner = page.evaluate("(() => { const r = document.querySelector('.xm-launch').getBoundingClientRect(); return [innerWidth - r.right, innerHeight - r.bottom]; })()")
    assert corner == [32, 32] or (20 <= corner[0] <= 40 and 20 <= corner[1] <= 40)      # on Overview the pill is in the lower right corner
    assert page.locator(".inst-tabs .tab").count() == 8 and page.locator(".inst-tabs").get_attribute("data-xm-title") == "Instance settings"
    assert not page.evaluate(VISIBLE, ".inst-tabs")      # Overview has no side menu in XMCL; the other tabs do
    page.locator('.xm-instance [data-key="launch-settings"]').click()
    page.wait_for_timeout(400)
    tops = page.locator(".inst-tabs .tab").evaluate_all("(els) => els.map((e) => e.getBoundingClientRect().top)")
    assert tops == sorted(tops) and len(set(tops)) == 8      # XMCL's menu: one under another
    for key, tab in (("launch-settings", "instance-settings"), ("screenshots", "instance-screenshots"), ("log", "instance-console")):
        page.locator(f'.xm-instance [data-key="{key}"]').click()
        page.wait_for_timeout(400)
        assert page.evaluate(TAB) == tab, key
    page.locator('.xm-head-btn[data-key="share"]').click()
    page.wait_for_selector("dialog.xm-dialog[open]", timeout=5000)      # VortexMC's export dialog (it once failed with "t is not defined")
    page.wait_for_timeout(600)
    assert page.locator("dialog[open] .btn-primary").is_enabled() and page.locator(".toast").count() == 0
    assert page.evaluate(FITS)
    page.context.close()
    assert problems == []


def test_content_card_counts_and_leads_to_vortex_tabs(browser, base):
    page, problems = open_page(browser, base, "#/instance?id=seed-1")
    page.wait_for_selector(".xm-content-row", timeout=5000)
    assert page.locator(".xm-content-row").evaluate_all("(els) => els.map((e) => e.dataset.key)") == ["mods", "resourcepacks", "shaderpacks", "worlds"]
    assert "Mods enabled" in page.locator('.xm-content-row[data-key="mods"]').inner_text() and "worlds" in page.locator('.xm-content-row[data-key="worlds"]').inner_text()
    assert page.locator('.xm-content-row[data-key="mods"] .xm-content-install').get_attribute("href") == "#/discover?instance=seed-1"
    page.locator('.xm-content-row[data-key="worlds"] .xm-content-open').click()
    page.wait_for_timeout(400)
    assert page.evaluate(TAB) == "instance-worlds" and not page.evaluate(VISIBLE, ".xm-content-card")      # the card belongs to Overview
    page.locator('.inst-tabs .tab[data-key="instance-overview"]').click()
    page.wait_for_timeout(300)
    page.locator('.xm-content-row[data-key="resourcepacks"] .xm-content-open').click()
    page.wait_for_timeout(700)
    assert page.evaluate("location.hash") == "#/packs?id=seed-1"
    page.context.close()
    assert problems == []


def test_old_links_other_instances_and_a_missing_one_still_work(browser, base):
    page, problems = open_page(browser, base, "#/instance?id=seed-1&tab=console")
    assert page.evaluate(TAB) == "instance-console"
    page.locator('.inst-tabs .tab[data-key="instance-overview"]').click()       # the card is added when Overview is first built
    page.wait_for_selector(".xm-content-card", timeout=5000)
    page.evaluate("location.hash = '#/instance?id=seed-1&focus=issues'")
    page.wait_for_timeout(800)
    assert page.evaluate(TAB) == "instance-health"
    page.evaluate("location.hash = '#/instance?id=nope'")
    page.wait_for_timeout(800)
    assert page.locator(".xm-instance").count() == 0 and page.locator('.page a[href="#/instances"]').count() == 1
    page.goto(page.url.split("?")[0] + "?mock=1&seed=many&skin=0&layout=xmcllayout#/instance?id=seed-9")       # a Horizon instance: its own tabs, no modpack export
    page.wait_for_selector(".xm-instance .inst-name", timeout=10000)
    page.wait_for_timeout(500)
    assert page.locator('.xm-head-btn[data-key="share"]').count() == 0 and page.locator(".xm-meta").count() == 3 and page.evaluate(FITS)
    page.context.close()
    assert problems == []


def test_instance_page_in_other_themes_lite_and_narrow_windows(browser, base):
    for query in ("theme=light", "theme=high-contrast", "theme=glass-dark", "lite=1", "motion=reduced"):
        for width in (900, 1100, 1400):
            for tab in ("overview", "settings"):
                page, problems = open_page(browser, base, f"#/instance?id=seed-1&tab={tab}", query=query, width=width)
                assert page.evaluate(VISIBLE, ".xm-launch .btn-play") and page.evaluate(FITS), (query, width, tab)
                page.context.close()
                assert problems == [], (query, width, tab)
    page, problems = open_page(browser, base, "#/instance?id=seed-1", width=760)       # under 860 px the menu lies across the top
    assert page.evaluate(FITS) and page.evaluate("getComputedStyle(document.querySelector('.inst-tabs')).flexDirection") == "row"
    page.context.close()
    assert problems == []


def test_store_has_xmcls_filter_column_and_installs_as_before(browser, base):
    page, problems = open_page(browser, base, "#/discover?instance=seed-1", width=1400)
    page.wait_for_selector(".disc .content-card", timeout=10000)
    box = page.evaluate("(() => { const f = document.querySelector('.disc-filters').getBoundingClientRect(), r = document.querySelector('.disc-results').getBoundingClientRect(); return [f.right <= r.left, Math.round(f.width)]; })()")
    assert box[0] and 280 <= box[1] <= 320      # the filters are XMCL's left column
    assert page.evaluate("getComputedStyle(document.querySelector('.disc-filters .field > label')).textTransform") == "uppercase"
    assert page.locator(".disc .tabs .tab").count() == 5 and page.locator(".disc .content-card").count() >= 6      # every kind and result is still there
    page.locator(".disc .content-card .content-actions .btn-icon").first.click()
    page.locator(".menu-item").first.wait_for(timeout=5000)
    page.keyboard.press("Escape")
    assert page.evaluate(FITS)
    page.context.close()
    page, problems2 = open_page(browser, base, "#/discover", width=900)      # narrow: VortexMC's Filters button, nothing cut off
    page.wait_for_selector(".disc .content-card", timeout=10000)
    assert page.evaluate(VISIBLE, ".disc-filter-toggle") and page.evaluate(FITS)
    page.context.close()
    assert problems == [] and problems2 == []


def test_settings_is_xmcls_menu_card_and_no_control_is_lost(browser, base):
    import json
    from pathlib import Path
    wanted = set(json.loads((Path(__file__).parent / "golden" / "settings_controls.json").read_text(encoding="utf-8")))
    page, problems = open_page(browser, base, "#/settings", width=1100)
    side = page.evaluate("(() => { const s = document.querySelector('.set-side'), c = getComputedStyle(s); return [Math.round(s.getBoundingClientRect().width), c.borderTopWidth, getComputedStyle(document.querySelector('.set-nav-title')).textTransform]; })()")
    assert side == [224, "1px", "uppercase"]      # XMCL's menu card with overline group names
    sections = page.locator(".set-nav-item").evaluate_all("(els) => els.map((e) => e.dataset.section)")
    assert sections == ["appearance", "layout", "home", "motion", "launcher", "java", "downloads", "storage", "security", "updates", "about"]
    seen = set()
    for section in sections:
        page.locator(f'.set-nav-item[data-section="{section}"]').click()
        page.wait_for_timeout(300)
        seen |= set(page.evaluate("[...document.querySelectorAll('.set-view:not([hidden]) [data-key]')].map((e) => e.dataset.key)"))
        assert page.evaluate(FITS), section
    assert wanted <= seen, sorted(wanted - seen)
    page.locator('.set-nav-item[data-section="layout"]').click()
    assert page.locator('input[name="layout"]:checked').get_attribute("value") == "xmcllayout"      # the way back to VortexMC's layout
    assert page.locator('input[name="layout"]').count() == len(LAYOUTS)      # every layout in the registry, whatever is added later
    page.context.close()
    assert problems == []


def test_store_and_settings_in_other_themes_and_lite(browser, base):
    for query in ("theme=light", "theme=high-contrast", "lite=1"):
        for width in (900, 1100, 1400):
            for route in ("#/discover", "#/settings?section=launcher", "#/accounts", "#/packs?id=seed-1"):
                page, problems = open_page(browser, base, route, query=query, width=width)
                assert page.evaluate(VISIBLE, ".xm-rail") and page.evaluate(FITS), (query, width, route)
                page.context.close()
                assert problems == [], (query, width, route)


def test_rail_instance_hover_card_shows_name_and_versions(browser, base):
    page, problems = open_page(browser, base, "#/instance?id=seed-1")
    page.locator(".xm-rail-instances .xm-rail-item").first.hover()
    page.wait_for_selector(".xm-rail-tip:not([hidden])", timeout=3000)
    tip = page.locator(".xm-rail-tip").inner_text()
    assert "Fabric Daily" in tip and "1.21.11" in tip and "0.16.9" in tip
    assert page.evaluate("(() => { const t = document.querySelector('.xm-rail-tip').getBoundingClientRect(), r = document.querySelector('.xm-rail-instances .xm-rail-item').getBoundingClientRect(); return t.left >= r.right; })()")   # beside the rail, not over it
    page.mouse.move(600, 300)
    assert page.evaluate("document.querySelector('.xm-rail-tip').hidden")
    page.context.close()
    assert problems == []


def test_content_card_flows_under_the_tiles_and_expands(browser, base):
    page, problems = open_page(browser, base, "#/instance?id=seed-1", width=1100, height=760)
    page.wait_for_selector(".xm-content-row", timeout=5000)
    assert page.evaluate("(() => { const c = document.querySelector('.xm-content-card').getBoundingClientRect(), t = [...document.querySelectorAll('.inst-tile, .inst-health')].map((e) => e.getBoundingClientRect()); return t.every((r) => r.bottom <= c.top + 1); })()")   # no overlap
    page.locator(".xm-content-card .xm-x-toggle").click()
    assert page.evaluate(VISIBLE, ".xm-dash") and not page.evaluate(VISIBLE, ".xm-content-card")
    assert page.locator(".xm-x-card").evaluate_all("(els) => els.map((e) => e.dataset.key)") == ["mods", "saves", "shader", "resourcepacks", "gallery"]
    page.locator(".xm-dash-wrap .xm-x-toggle").click()
    assert page.evaluate(VISIBLE, ".xm-content-card") and not page.evaluate(VISIBLE, ".xm-dash")
    page.evaluate("document.querySelector('.xm-instance').removeAttribute('data-card')")
    page.set_viewport_size({"width": 900, "height": 480})      # too short for the card: it expands by itself
    page.wait_for_timeout(300)
    assert page.evaluate(VISIBLE, ".xm-dash") and not page.evaluate(VISIBLE, ".xm-content-card")
    page.context.close()
    assert problems == []


def test_settings_tab_is_built_once_with_its_xmcl_cards(browser, base):
    page, problems = open_page(browser, base, "#/instance?id=seed-1")
    page.locator('.xm-instance [data-key="launch-settings"]').click()
    page.wait_for_selector('[data-view="settings"] .xm-versions', timeout=3000)
    page.evaluate("window.__adds = 0; new MutationObserver((ms) => { for (const m of ms) for (const n of m.addedNodes) if (n.nodeType === 1 && n.matches?.('.xm-versions, .servers-card')) window.__adds++; }).observe(document.getElementById('view'), { childList: true, subtree: true })")
    page.wait_for_timeout(800)
    assert page.evaluate("window.__adds") == 0 and page.locator(".xm-versions").count() == 1      # nothing is added after the tab is on screen
    page.context.close()
    assert problems == []


def _appearance_flow(page, problems):
    page.locator('.inst-tabs .tab[data-key="instance-appearance"]').click()
    page.wait_for_selector('[data-view="appearance"] [data-key="inst-look-on"]', timeout=3000)
    root = "document.documentElement"
    before = page.evaluate(f"getComputedStyle({root}).getPropertyValue('--accent').trim()")
    page.locator('[data-view="appearance"] [data-key="inst-look-on"]').set_checked(True, force=True)
    page.wait_for_selector('[data-view="appearance"] [data-key="inst-rounded"]', timeout=3000)
    # the instance's look belongs to the instance: no list of global looks (Settings, chip, palette) shows it
    assert page.evaluate("import('./js/preset_engine.js').then((m) => [m.allPresets().some((p) => p.id.startsWith('i-')), m.userPresets().length, m.findPreset(Object.values(m.currentUi?.().instance_presets ?? {})[0] ?? '') !== undefined])")[:2] == [False, 0]
    page.locator('[data-view="appearance"] .swatch').nth(2).click()      # #c58bff
    page.wait_for_timeout(500)
    assert page.evaluate(f"getComputedStyle({root}).getPropertyValue('--accent').trim()") != before      # the page wears the instance's look
    page.locator('[data-view="appearance"] [data-key="inst-rounded"]').set_checked(False, force=True)
    page.wait_for_timeout(300)
    assert page.evaluate(f"getComputedStyle({root}).getPropertyValue('--radius').trim()").startswith("0")
    saved = page.evaluate("import('./js/api.js').then((m) => m.api.get_config()).then((c) => [Object.keys(c.ui.instance_presets), c.ui.presets.map((p) => p.values.radius)])")
    page.wait_for_timeout(500)
    saved = page.evaluate("import('./js/api.js').then((m) => m.api.get_config()).then((c) => [Object.keys(c.ui.instance_presets), c.ui.presets.map((p) => p.values.radius)])")
    assert saved == [["seed-1" if "layout=vortex" in page.url else "xmcllayout_seed-1"], [0]]      # looks are kept per layout
    page.locator('[data-view="appearance"] [data-key="inst-look-on"]').set_checked(False, force=True)      # back to the global theme
    page.wait_for_timeout(700)
    assert page.evaluate(f"getComputedStyle({root}).getPropertyValue('--accent').trim()") == before
    saved = page.evaluate("import('./js/api.js').then((m) => m.api.get_config()).then((c) => [Object.keys(c.ui.instance_presets), c.ui.presets.length])")
    assert saved == [[], 0]
    page.context.close()
    assert problems == []


def test_instance_wallpaper_is_its_own_and_the_main_background_stays(browser, base):
    page, problems = _open(browser, base, "#/instance?id=seed-1&tab=appearance", query="layout=vortex")
    page.locator('[data-view="appearance"] [data-key="inst-look-on"]').set_checked(True, force=True)
    page.wait_for_selector('[data-view="appearance"] input[type=file][accept*="image"]', state="attached", timeout=3000)
    png = bytes.fromhex("89504e470d0a1a0a0000000d4948445200000001000000010806000000" "1f15c4890000000d49444154789c6360000002000001e221bc330000000049454e44ae426082")
    page.locator('[data-view="appearance"] input[type=file][accept*="image"]').set_input_files(files=[{"name": "w.png", "mimeType": "image/png", "buffer": png}])
    page.wait_for_selector('[data-view="appearance"] [data-key="inst-bg-remove"]', timeout=3000)
    ui = page.evaluate("import('./js/api.js').then((m) => m.api.get_config()).then((c) => c.ui)")
    assert ui["presets"][0]["values"]["bg_image"] and not ui["bg_image"]      # the main background was not touched
    page.locator('[data-view="appearance"] [data-key="inst-bg-remove"]').click()
    page.wait_for_selector('[data-view="appearance"] input[type=file][accept*="image"]', state="attached", timeout=3000)
    assert page.evaluate("import('./js/api.js').then((m) => m.api.get_config()).then((c) => 'bg_image' in c.ui.presets[0].values)") is False
    page.context.close()
    assert problems == []


def test_instance_appearance_tab_in_the_xmcl_layout(browser, base):
    page, problems = open_page(browser, base, "#/instance?id=seed-1")
    page.locator('.xm-instance [data-key="launch-settings"]').click()
    _appearance_flow(page, problems)


def test_instance_appearance_tab_in_the_vortex_layout(browser, base):
    page, problems = _open(browser, base, "#/instance?id=seed-1&tab=settings", query="layout=vortex")
    _appearance_flow(page, problems)
