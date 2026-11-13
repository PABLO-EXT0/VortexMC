"""Prism Layout's windows: the instance window and the New Instance dialog (docs/layouts/prism/SPEC.md 1.2, 1.3)."""
import pytest

from prismfx import base, browser, open_page, saved  # noqa: F401


# --- instance window (SPEC.md 1.2) -------------------------------------------------------------------------------------

PRISM_TABS = ["console", "version", "mods", "resourcepacks", "shaderpacks", "notes", "worlds", "servers", "screenshots", "settings"]
VORTEX_TABS = ["overview", "health", "modpack", "performance"]
PANE_FITS = "(() => { const p = document.getElementById('pl-pane'); return p.scrollWidth <= p.clientWidth + 1 && document.documentElement.scrollWidth <= innerWidth; })()"


def test_instance_window_lists_prisms_pages_first_then_vortex_pages(browser, base):
    page, problems = open_page(browser, base, "#/instance?id=seed-1")
    assert page.locator(".pl-host-title").inner_text() == "Edit Instance (Fabric Daily)"
    assert page.locator(".pl-side-item").evaluate_all("(els) => els.map((e) => e.dataset.key.replace('instance-', ''))") == PRISM_TABS + VORTEX_TABS
    assert page.locator(".pl-side-item[data-vortex]").evaluate_all("(els) => els.map((e) => e.dataset.key.replace('instance-', ''))") == VORTEX_TABS
    assert page.locator('.pl-side-item[aria-selected="true"]').get_attribute("data-key") == "instance-console"      # Prism opens on the log
    assert page.locator(".pl-window-buttons .pl-button").evaluate_all("(els) => els.map((e) => e.dataset.key)") == ["win-launch", "win-kill", "win-close"]
    page.locator('[data-key="win-close"]').click()
    page.wait_for_timeout(500)
    assert page.evaluate("location.hash") == "#/instances"
    page.context.close()
    assert problems == []


@pytest.mark.parametrize("width", [900, 1100, 1400])
def test_every_instance_page_opens_and_fits(browser, base, width):
    page, problems = open_page(browser, base, "#/instance?id=seed-1", width=width)
    for tab in PRISM_TABS + VORTEX_TABS:
        page.locator(f'[data-key="instance-{tab}"]').click()
        page.wait_for_timeout(450)
        assert page.locator(f'#pl-pane [data-pane="{tab}"]').is_visible(), tab
        assert page.locator("#pl-pane > :not([hidden])").count() == 1, tab
        assert page.evaluate(PANE_FITS), (tab, width)
        assert page.evaluate("location.hash").endswith(f"&tab={tab}")
    assert page.locator("#packs-panel").count() <= 1          # the Packs page is in the document once at most
    page.context.close()
    assert problems == []


def test_links_from_other_pages_open_the_matching_instance_page(browser, base):
    for query, want in (("&tab=console", "console"), ("&focus=issues", "health"), ("&tab=content", "mods"), ("&tab=settings", "settings"), ("&tab=nope", "console")):
        page, problems = open_page(browser, base, f"#/instance?id=seed-1{query}")
        assert page.locator('.pl-side-item[aria-selected="true"]').get_attribute("data-key") == f"instance-{want}", query
        page.context.close()
        assert problems == []


def test_notes_are_saved_per_instance_and_the_vortex_cards_keep_their_controls(browser, base):
    page, problems = open_page(browser, base, "#/instance?id=seed-1&tab=notes")
    page.locator('[data-key="notes"]').fill("bring torches")
    page.locator('[data-key="instance-version"]').click()
    assert saved(page)["notes"] == {"seed-1": "bring torches"}
    assert page.locator('#pl-pane [data-pane="version"] .pl-table tbody tr').count() == 2      # Minecraft and the loader
    assert page.locator('#pl-pane [data-pane="version"] [data-key="install-loader"]').is_visible()
    page.locator('[data-key="instance-notes"]').click()
    assert page.locator('[data-key="notes"]').input_value() == "bring torches"
    page.locator('[data-key="notes"]').fill("")
    page.locator('[data-key="instance-settings"]').click()
    assert saved(page)["notes"] == {}
    page.context.close()
    assert problems == []


def test_instance_window_launches_and_ctrl_k_kills(browser, base):
    page, problems = open_page(browser, base)
    plain = page.evaluate("import('./js/api.js').then((m) => m.api.list_instances()).then((r) => r.instances.find((i) => i.name === 'Plain Survival').id)")
    page.evaluate("(id) => { location.hash = '#/instance?id=' + id; }", plain)      # an instance with nothing to warn about
    page.wait_for_selector('[data-key="win-launch"]')
    assert page.locator('[data-key="win-kill"]').is_disabled()
    page.locator('[data-key="win-launch"]').click()
    page.wait_for_function("!document.querySelector('[data-key=\"win-kill\"]').disabled", timeout=15000)
    assert page.locator('[data-key="win-launch"]').is_disabled()
    page.keyboard.press("Control+k")
    page.wait_for_function("document.querySelector('[data-key=\"win-kill\"]').disabled", timeout=15000)
    page.context.close()
    assert problems == []


def test_instance_window_in_other_themes(browser, base):
    for query in ("theme=light", "theme=high-contrast", "theme=glass-dark", "lite=1", "motion=reduced"):
        page, problems = open_page(browser, base, "#/instance?id=seed-1&tab=mods", query=f"layout=prismlayout&{query}", width=900)
        assert page.evaluate(PANE_FITS), query
        page.context.close()
        assert problems == [], query


# --- New Instance (SPEC.md 1.3) ----------------------------------------------------------------------------------------

def open_new(page):
    page.locator('.pl-tool[data-key="add"]').click()
    page.wait_for_selector("dialog.pl-dialog[open]")
    page.wait_for_selector('[data-key="version-table"] tbody tr')
    page.wait_for_timeout(450)      # the dialog's opening animation moves it; clicks wait until it is still


def test_new_instance_dialog_has_prisms_sources_then_vortex(browser, base):
    page, problems = open_page(browser, base)
    open_new(page)
    assert page.locator("dialog .pl-side-item").evaluate_all("(els) => els.map((e) => [e.dataset.key, 'vortex' in e.dataset])") == [
        ["new-custom", False], ["new-import", False], ["new-curseforge", False], ["new-modrinth", False], ["new-more", True]]
    assert page.locator('dialog [data-key="version-table"] thead th').all_inner_texts() == ["Version", "Released", "Type"]
    assert page.locator('dialog [data-key="version-table"] tr[aria-selected="true"] td').first.inner_text() == "26.3"      # the latest release
    assert page.locator('dialog [data-key="loader-liteloader"]').is_disabled() and page.locator('dialog [data-key="filter-experiment"]').is_disabled()
    before = page.locator('dialog [data-key="version-table"] tbody tr').count()
    page.locator('dialog label.check:has([data-key="filter-snapshot"])').click()
    assert page.locator('dialog [data-key="version-table"] tbody tr').count() > before
    page.locator('dialog [data-key="version-search"]').fill("1.21")
    assert page.locator('dialog [data-key="version-table"] tbody td:first-child').all_inner_texts() == ["1.21.11"]
    for key in ("new-import", "new-curseforge", "new-modrinth", "new-more", "new-custom"):
        page.locator(f'dialog [data-key="{key}"]').click()
        page.wait_for_timeout(500)
        assert page.evaluate("(() => { const d = document.querySelector('dialog[open]').getBoundingClientRect(); return d.left >= 0 && d.right <= innerWidth && d.bottom <= innerHeight; })()"), key
    assert page.locator('dialog [data-key="import-modpack"], dialog [data-key="import-zip"], dialog [data-key="more-new"], dialog [data-key="more-launchers"]').count() == 4
    page.locator('dialog [data-key="new-cancel"]').click()
    page.wait_for_function("!document.querySelector('dialog[open]')")
    page.context.close()
    assert problems == []


def test_creating_an_instance_with_a_loader_puts_it_in_its_group_and_selects_it(browser, base):
    page, problems = open_page(browser, base)
    open_new(page)
    page.locator('dialog [data-key="new-name"]').fill("Quilt Test")
    page.locator('dialog [data-key="new-group"]').fill("Testing")
    page.locator('dialog [data-key="loader-quilt"]').check()
    page.wait_for_selector('dialog [data-key="loader-table"] tbody tr[aria-selected="true"]')
    assert not page.locator('dialog [data-key="new-ok"]').is_disabled()
    page.locator('dialog [data-key="new-ok"]').click()
    page.wait_for_function("!document.querySelector('dialog[open]') && document.querySelector('.pl-instbar-name')?.textContent === 'Quilt Test'", timeout=10000)
    assert page.evaluate("location.hash").startswith("#/instances?select=")
    assert page.locator(".pl-group-name").all_inner_texts() == ["Testing", "Ungrouped"]
    assert page.locator('.pl-group[data-group="Testing"] .pl-tile-name').all_inner_texts() == ["Quilt Test"]
    assert "Quilt" in page.locator(".pl-status-left").inner_text()
    page.context.close()
    assert problems == []


def test_a_modpack_is_picked_with_its_version_and_handed_to_the_review(browser, base):
    page, problems = open_page(browser, base)
    open_new(page)
    page.locator('dialog [data-key="new-modrinth"]').click()
    page.wait_for_selector("dialog .pl-pack")
    assert page.locator('dialog [data-key="new-ok"]').is_disabled()
    page.locator("dialog .pl-pack").first.click()
    page.wait_for_function("document.querySelector('dialog [data-key=\"pack-version\"]').options.length > 0")
    assert not page.locator('dialog [data-key="new-ok"]').is_disabled() and page.locator("dialog .pl-packabout strong").inner_text()
    page.locator('dialog [data-key="new-ok"]').click()
    page.wait_for_selector('dialog[open]:not([data-pl-size="new-instance"])', timeout=20000)      # VortexMC's modpack review
    page.context.close()
    assert problems == []


def test_create_instance_on_a_group_prefills_it_and_the_dialog_fits_small_windows_and_themes(browser, base):
    page, problems = open_page(browser, base)
    page.locator(".pl-view").click(position={"x": 600, "y": 400}, button="right")
    page.locator('.menu-item[data-key="create"]').click()
    page.wait_for_selector("dialog.pl-dialog[open]")
    assert page.locator('dialog [data-key="new-group"]').input_value() == ""
    page.context.close()
    assert problems == []
    for query, width, height in (("theme=light", 900, 620), ("theme=high-contrast", 1100, 760), ("lite=1", 900, 620), ("motion=reduced", 1400, 820)):
        page, problems = open_page(browser, base, query=f"layout=prismlayout&{query}", width=width, height=height)
        open_new(page)
        assert page.evaluate("(() => { const d = document.querySelector('dialog[open]').getBoundingClientRect(); return d.left >= 0 && d.right <= innerWidth && d.top >= 0 && d.bottom <= innerHeight; })()"), query
        page.context.close()
        assert problems == [], query


# --- Settings, Accounts, credits, and nothing unreachable (SPEC.md 1.5, 1.6, 5) --------------------------------------------

def test_settings_has_prisms_pages_then_vortex_sections_and_no_control_is_lost(browser, base):
    import json
    from pathlib import Path
    wanted = set(json.loads((Path(__file__).parent / "golden" / "settings_controls.json").read_text(encoding="utf-8")))
    page, problems = open_page(browser, base, "#/settings", width=900)
    assert page.locator(".pl-host-title").inner_text() == "Settings"
    keys = page.locator(".pl-side-item").evaluate_all("(els) => els.map((e) => [e.dataset.section, 'vortex' in e.dataset])")
    assert [k for k, v in keys if not v] == ["general", "language", "prism-appearance", "minecraft", "prism-java", "accounts"]
    assert [k for k, v in keys if v] == ["appearance", "layout", "home", "motion", "launcher", "java", "downloads", "storage", "security", "updates", "about", "search"]
    assert page.locator('.pl-side-item[aria-selected="true"]').get_attribute("data-section") == "general"
    seen = set()
    for section, _ in keys:
        page.locator(f'.pl-side-item[data-section="{section}"]').click()
        page.wait_for_timeout(300)
        seen |= set(page.evaluate("[...document.querySelectorAll('#pl-pane > :not([hidden]) [data-key]')].map((e) => e.dataset.key)"))
        assert page.evaluate("(() => { const p = document.getElementById('pl-pane'); return p.scrollWidth <= p.clientWidth + 1; })()"), section
    assert wanted <= seen, sorted(wanted - seen)
    page.locator('.pl-side-item[data-section="layout"]').click()
    assert page.locator('input[name="layout"]:checked').get_attribute("value") == "prismlayout"      # the way back to VortexMC's layout
    page.context.close()
    assert problems == []


def test_old_settings_links_still_land(browser, base):
    for query, want in (("?section=updates", "updates"), ("?focus=trash", "storage"), ("?section=java", "java"), ("", "general")):
        page, problems = open_page(browser, base, f"#/settings{query}")
        assert page.locator('.pl-side-item[aria-selected="true"]').get_attribute("data-section") == want, query
        page.context.close()
        assert problems == []
    page, problems = open_page(browser, base, "#/accounts")
    assert page.locator('.pl-side-item[aria-selected="true"]').get_attribute("data-section") == "accounts"
    page.context.close()
    assert problems == []


def test_the_layout_credits_prism_launcher(browser, base):
    page, problems = open_page(browser, base)
    page.locator('.pl-tool[data-key="help"]').click()
    page.locator('.menu-item[data-key="about-layout"]').click()
    page.wait_for_selector("dialog.pl-dialog[open]")
    text = page.locator("dialog[open]").inner_text()
    assert "Prism Launcher" in text and "consent" in text and "No Prism Launcher code or artwork" in text
    page.context.close()
    assert problems == []


def test_every_route_and_shortcut_of_the_inventory_stays_reachable(browser, base):
    """UI_INVENTORY.md 1 and 4: each route opens in Prism Layout, and VortexMC's own shortcuts still answer."""
    page, problems = open_page(browser, base)
    for route, marker in (("#/", ".home-grid"), ("#/instances", ".pl-view"), ("#/horizon", ".page"), ("#/discover", ".page"), ("#/accounts", ".page"),
                          ("#/settings", ".pl-sidelist"), ("#/instance?id=seed-1", ".pl-sidelist"), ("#/packs?id=seed-1", ".packs"), ("#/skin", ".page"),
                          ("#/security", ".page"), ("#/trash?tab=worlds", ".page"), ("#/design", ".page"), ("#/themelab", ".page")):
        page.evaluate("(h) => { location.hash = h; }", route)
        page.wait_for_timeout(800)
        assert page.locator(f"#view {marker}").count() >= 1 and page.locator("#view .empty-state.is-danger").count() == 0, route
    page.evaluate("location.hash = '#/instances'")
    page.wait_for_timeout(600)
    page.locator(".pl-statusbar").click(position={"x": 5, "y": 5})
    page.keyboard.press("?")
    page.wait_for_selector("dialog[open]")                       # the shortcuts list
    page.keyboard.press("Escape")
    page.wait_for_function("!document.querySelector('dialog[open]')")
    page.keyboard.press("Control+,")
    page.wait_for_timeout(600)
    assert page.evaluate("location.hash").startswith("#/settings")
    page.context.close()
    assert problems == []
