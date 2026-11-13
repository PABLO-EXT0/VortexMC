"""Prism Layout's rebuilt pages (docs/layouts/prism/SPEC.md 1.2, 1.4-1.6): item tables with Prism's actions toolbar,
the resource browser with project pictures, movable and resizable dialogs, Prism's Settings pages, Accounts, the log,
the menu bar and News."""
import pytest

from prismfx import base, browser, open_page, saved  # noqa: F401

MODS_ACTIONS = ["download", "update", "change-version", "lock", "unlock", "add-file", "remove", "enable", "disable",
                "homepage", "export-list", "folder", "configs", "undo"]


def bar_keys(page):
    return page.locator("#pl-pane > :not([hidden]) .pl-actions .pl-action").evaluate_all("(els) => els.map((e) => e.dataset.key)")


def test_mods_page_is_a_table_with_prisms_toolbar_and_toggles_mods(browser, base):
    page, problems = open_page(browser, base, "#/instance?id=seed-1&tab=mods")
    pane = page.locator('#pl-pane [data-pane="mods"]')
    assert pane.locator("thead th").all_inner_texts() == ["Enable", "Name", "Version", "Provider", "Size"]
    assert bar_keys(page) == MODS_ACTIONS
    assert pane.locator('[data-key="lock"]').is_disabled() and pane.locator('[data-key="lock"]').get_attribute("title") == "Not available in VortexMC"
    status = pane.locator(".pl-note[role=status]").last.inner_text()
    row = pane.locator("tbody tr", has_text="Hearth & Home")
    assert not row.locator("input[type=checkbox]").is_checked()
    row.locator("td").nth(1).click()
    assert not pane.locator('[data-key="enable"]').is_disabled() and pane.locator('[data-key="disable"]').is_disabled()
    pane.locator('[data-key="enable"]').click()
    page.wait_for_function("document.querySelector('#pl-pane [data-pane=\"mods\"] tbody tr:nth-child(6) input').checked", timeout=5000)
    assert pane.locator(".pl-note[role=status]").last.inner_text() != status
    pane.locator('[data-key="mod-search"]').fill("tidy")
    assert pane.locator("tbody tr").count() == 2
    page.context.close()
    assert problems == []


def test_check_for_updates_lists_updates_and_applies_the_ticked_ones(browser, base):
    page, problems = open_page(browser, base, "#/instance?id=seed-1&tab=mods")
    page.locator('#pl-pane [data-key="update"]').click()
    page.wait_for_selector('dialog[open] [data-key="updates-ok"]')
    boxes = page.locator("dialog[open] .pl-review input[type=checkbox]")
    assert boxes.count() == 2
    boxes.first.uncheck()
    page.locator('dialog[open] [data-key="updates-ok"]').click()
    page.wait_for_function("[...document.querySelectorAll('#pl-pane tbody tr')].some((r) => r.textContent.includes('1.0.0') && r.textContent.includes('Quiet Caves'))", timeout=15000)
    assert "1.4.0" in page.locator('#pl-pane tbody tr', has_text="Lumen Tweaks").inner_text()      # unticked: not updated
    page.context.close()
    assert problems == []


def test_download_mods_shows_pictures_selects_several_and_reviews_them(browser, base):
    page, problems = open_page(browser, base, "#/instance?id=seed-1&tab=mods")
    page.locator('#pl-pane [data-key="download"]').click()
    page.wait_for_selector("dialog[open] .pl-pack")
    page.wait_for_timeout(400)
    assert page.locator("dialog[open] .pl-pack .pl-pack-img").count() == page.locator("dialog[open] .pl-pack").count()   # a picture (or its stand-in) per project
    assert page.locator('dialog[open] [data-key="download-review"]').is_disabled()
    for n in (0, 1):
        page.locator("dialog[open] .pl-pack").nth(n).click()
        page.wait_for_function("!document.querySelector('dialog[open] [data-key=\"pack-select\"]').disabled", timeout=5000)
        page.locator('dialog[open] [data-key="pack-select"]').click()
    assert page.locator("dialog[open] .pl-pack.is-picked").count() == 2
    assert page.locator("dialog[open] .pl-packabout strong").inner_text()
    page.locator('dialog[open] [data-key="download-review"]').click()
    page.wait_for_selector('dialog[open] [data-key="review-ok"]')
    assert page.locator("dialog[open] .pl-review li").count() == 2
    page.locator('dialog[open] [data-key="review-ok"]').click()
    page.wait_for_function("!document.querySelector('dialog[open]')", timeout=20000)
    page.context.close()
    assert problems == []


def test_dialogs_move_by_their_title_resize_and_remember_their_size(browser, base):
    page, problems = open_page(browser, base)
    page.locator('.pl-tool[data-key="add"]').click()
    page.wait_for_selector("dialog.pl-dialog.is-placed[open]")
    box = page.locator("dialog[open]").bounding_box()
    assert page.evaluate("getComputedStyle(document.querySelector('dialog[open]')).resize") == "both"
    head = page.locator("dialog[open] .dialog-head")
    hb = head.bounding_box()
    page.mouse.move(hb["x"] + 60, hb["y"] + hb["height"] / 2)
    page.mouse.down(); page.mouse.move(hb["x"] + 60 - 120, hb["y"] + hb["height"] / 2 + 40, steps=4); page.mouse.up()
    moved = page.locator("dialog[open]").bounding_box()
    assert round(moved["x"]) == round(box["x"]) - 120 and round(moved["y"]) == round(box["y"]) + 40
    page.evaluate("(() => { const d = document.querySelector('dialog[open]'); d.style.width = '820px'; d.style.height = '560px'; })()")
    page.wait_for_timeout(700)
    page.locator('dialog[open] [data-key="new-cancel"]').click()
    page.wait_for_function("!document.querySelector('dialog[open]')")
    page.locator('.pl-tool[data-key="add"]').click()
    page.wait_for_selector("dialog.pl-dialog.is-placed[open]")
    again = page.locator("dialog[open]").bounding_box()
    assert (round(again["width"]), round(again["height"])) == (820, 560)
    split = page.locator("dialog[open] .pl-splitter")
    assert split.count() == 0      # Custom has no splitter; Modrinth has one
    page.locator('dialog[open] [data-key="new-modrinth"]').click()
    assert page.locator("dialog[open] .pl-splitter").is_visible()
    page.context.close()
    assert problems == []


def test_worlds_servers_screenshots_and_version_pages(browser, base):
    page, problems = open_page(browser, base, "#/instance?id=seed-1&tab=worlds")
    assert page.locator('#pl-pane [data-pane="worlds"] thead th').all_inner_texts() == ["Name", "Game Mode", "Last Played", "Size", "Info"]
    page.locator('#pl-pane [data-pane="worlds"] tbody tr', has_text="Cozy Hills").locator("td").first.click()
    assert not page.locator('#pl-pane [data-pane="worlds"] [data-key="join"]').is_disabled()
    page.locator('#pl-pane [data-pane="worlds"] [data-key="backups"]').click()
    page.wait_for_selector("dialog[open] .pl-table")
    page.keyboard.press("Escape")
    page.wait_for_function("!document.querySelector('dialog[open]')")
    page.locator('[data-key="instance-servers"]').click()
    page.wait_for_function("document.querySelector('#pl-pane [data-pane=\"servers\"] tbody tr td:last-child')?.textContent.includes('ms')", timeout=5000)
    page.locator('#pl-pane [data-pane="servers"] tbody tr').first.locator("td").nth(1).click()
    page.locator('[data-key="server-name"]').fill("Renamed")
    page.locator('[data-key="server-name"]').press("Tab")
    page.wait_for_function("document.querySelector('#pl-pane [data-pane=\"servers\"] tbody tr').textContent.includes('Renamed')", timeout=5000)
    page.locator('[data-key="instance-screenshots"]').click()
    page.wait_for_selector("#pl-pane .pl-shot")
    page.locator("#pl-pane .pl-shot").first.click()
    assert not page.locator('#pl-pane [data-pane="screenshots"] [data-key="delete"]').is_disabled()
    page.locator('[data-key="instance-version"]').click()
    assert page.locator('#pl-pane [data-pane="version"] tbody tr').all_inner_texts()[0].startswith("Minecraft")
    page.context.close()
    assert problems == []


def test_minecraft_log_follows_finds_and_clears(browser, base):
    page, problems = open_page(browser, base)
    plain = page.evaluate("import('./js/api.js').then((m) => m.api.list_instances()).then((r) => r.instances.find((i) => i.name === 'Plain Survival').id)")
    page.evaluate("(id) => { location.hash = '#/instance?id=' + id + '&tab=console'; }", plain)
    page.wait_for_selector('[data-key="win-launch"]')
    page.locator('[data-key="win-launch"]').click()
    page.wait_for_function("document.querySelectorAll('.pl-log .pl-log-line').length >= 2", timeout=15000)
    word = page.locator(".pl-log .pl-log-line").nth(1).inner_text().split()[-1]
    page.keyboard.press("Control+f")
    assert page.evaluate("document.activeElement.dataset.key") == "log-search"
    page.keyboard.type(word)
    page.keyboard.press("Enter")
    assert page.locator(".pl-log .is-hit").count() == 1
    page.locator('[data-key="log-wrap"]').uncheck()
    assert "is-wrap" not in page.locator(".pl-log").get_attribute("class")
    page.locator('[data-key="log-clear"]').click()
    assert page.locator(".pl-log .pl-log-line").count() == 0
    page.context.close()
    assert problems == []


def test_prism_settings_pages_save_what_vortexmc_keeps(browser, base):
    page, problems = open_page(browser, base, "#/settings?section=general")
    page.locator('[data-key="pl-sort-name"]').check()
    page.locator('[data-key="pl-dblclick"]').check()
    page.wait_for_timeout(500)
    cfg = page.evaluate("import('./js/api.js').then((m) => m.api.get_config())")
    assert cfg["ui"]["instances_sort"] == "name" and cfg["ui"]["prismlayout"]["edit_on_double_click"] is True
    page.locator('[data-key="max_parallel"]').fill("5")
    page.locator('[data-key="max_parallel"]').press("Tab")
    page.wait_for_timeout(400)
    assert page.evaluate("import('./js/api.js').then((m) => m.api.get_config()).then((c) => c.downloads.max_parallel)") == 5
    page.locator('.pl-side-item[data-section="prism-appearance"]').click()
    page.locator('[data-key="pl-theme"]').select_option("light")
    page.wait_for_timeout(500)
    assert page.evaluate("document.documentElement.dataset.theme") == "light"
    page.locator('.pl-side-item[data-section="prism-java"]').click()
    assert page.locator('#pl-pane [data-pane="prism-java"] tbody tr').count() == 2
    page.locator('.pl-side-item[data-section="search"]').click()
    page.locator('[data-key="settings-search-box"]').fill("menubar")
    page.locator(".pl-hit").first.click()
    assert page.locator('.pl-side-item[aria-selected="true"]').get_attribute("data-section") == "general"
    page.context.close()
    assert problems == []


def test_accounts_page_adds_an_offline_account_and_sets_the_default(browser, base):
    page, problems = open_page(browser, base, "#/accounts")
    pane = page.locator('#pl-pane [data-pane="accounts"]')
    assert pane.locator("thead th").all_inner_texts() == ["Default", "Username", "Type", "Status"]
    pane.locator('[data-key="add-offline"]').click()
    page.locator('dialog[open] [data-key="offline-name"]').fill("Alex_Test")
    page.locator('dialog[open] [data-key="offline-ok"]').click()
    page.wait_for_function("[...document.querySelectorAll('#pl-pane tbody tr')].some((r) => r.textContent.includes('Alex_Test'))", timeout=5000)
    pane.locator("tbody tr", has_text="Alex_Test").locator("td").nth(1).click()
    pane.locator('[data-key="set-default"]').click()
    page.wait_for_function("document.querySelector('#pl-pane tbody tr:last-child td:first-child svg')", timeout=5000)
    assert page.evaluate("import('./js/store.js').then((m) => m.store.get().accounts.accounts.find((a) => a.id === m.store.get().accounts.active).name)") == "Alex_Test"
    page.context.close()
    assert problems == []


def test_menu_bar_status_bar_and_news(browser, base):
    page, problems = open_page(browser, base)
    page.locator('[data-key="more-news"]').click()
    page.wait_for_selector("dialog[open] .pl-news-article h3")
    page.keyboard.press("Escape")
    page.wait_for_function("!document.querySelector('dialog[open]')")
    page.evaluate("import('./js/layouts/prismlayout/state.js').then((m) => m.saveState({ menubar: true, statusbar_hidden: true }))")
    page.wait_for_timeout(400)
    assert page.locator(".pl-menubar").is_visible() and page.locator(".pl-toolbar").is_hidden() and page.locator(".pl-statusbar").is_hidden()
    for moved in ("#palette-button", "#notify", "#task-pill", "#account-menu"):
        assert page.evaluate("(sel) => !!document.querySelector(sel).closest('.pl-menubar')", moved), moved
    page.locator('[data-key="menu-file"]').click()
    labels = page.locator(".menu-item .menu-item-label").all_inner_texts()
    assert labels[0] == "Add Instance" and "Rename" in labels and labels[-1] == "Close Window"
    page.keyboard.press("Escape")
    page.locator('[data-key="menu-view"]').click()
    page.locator('.menu-item[data-key="toggle-menubar"]').click()
    page.wait_for_timeout(400)
    assert page.locator(".pl-toolbar").is_visible() and page.locator(".pl-menubar").is_hidden()
    page.context.close()
    assert problems == []


@pytest.mark.parametrize("width", [900, 1400])
def test_rebuilt_pages_fit_in_other_themes(browser, base, width):
    for query in ("theme=light", "theme=high-contrast", "lite=1"):
        for route in ("#/instance?id=seed-1&tab=mods", "#/instance?id=seed-1&tab=settings", "#/settings?section=general", "#/accounts"):
            page, problems = open_page(browser, base, route, query=f"layout=prismlayout&{query}", width=width)
            assert page.evaluate("(() => { const p = document.getElementById('pl-pane'); return p.scrollWidth <= p.clientWidth + 1 && document.documentElement.scrollWidth <= innerWidth; })()"), (query, route, width)
            page.context.close()
            assert problems == [], (query, route)
