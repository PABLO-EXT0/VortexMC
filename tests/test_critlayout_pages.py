"""Crit layout pages (docs/layouts/Crit/PLAN.md): Instances (grid, list, menu), New instance, Import, and the modals an instance
opens (Console, Screenshots, View addons with version switch, and VortexMC's own instance features)."""
import pytest

from prismfx import VISIBLE, base, browser, open_page as _open  # noqa: F401

FITS = "document.documentElement.scrollWidth <= innerWidth && (() => { const v = document.getElementById('view'); return v.scrollWidth <= v.clientWidth; })()"


def open_page(browser, base, route="", query="", **kw):
    return _open(browser, base, route, query=f"layout=critlayout&{query}", **kw)


def test_instances_grid_has_a_card_each_the_check_on_the_current_and_the_create_card(browser, base):
    page, problems = open_page(browser, base, "#/instances")
    assert page.locator(".cr-icard").count() == 3 and page.evaluate(VISIBLE, ".cr-icreate")
    assert page.locator(".cr-icard.is-current").count() == 1 and page.evaluate("getComputedStyle(document.querySelector('.cr-icard.is-current .cr-check')).display") == "grid"
    card = page.locator(".cr-icard").first
    assert [b.inner_text().strip() for b in card.locator(".cr-icard-bar > .cr-btn, .cr-icard-bar > .cr-play").all()[:3]] == ["Play", "Mods", "Screenshots"]
    assert card.locator(".cr-more-btn").count() == 1 and page.locator(".cr-seg-item").count() == 2
    assert page.locator(".cr-phead .cr-title").inner_text() == "Instances" and "game folder" in page.locator(".cr-sub").inner_text()
    assert page.evaluate(FITS)
    page.context.close()
    assert problems == []


def test_clicking_a_card_makes_it_the_current_instance_and_the_rail_follows(browser, base):
    page, problems = open_page(browser, base, "#/instances")
    second = page.locator(".cr-icard").nth(1)
    second.locator(".cr-iname").click()
    page.wait_for_timeout(300)
    assert second.evaluate("(e) => e.classList.contains('is-current')") and page.locator(".cr-icard.is-current").count() == 1
    assert page.locator(".cr-rail-instances .is-current").get_attribute("data-id") == second.get_attribute("data-id")
    page.context.close()
    assert problems == []


def test_list_view_has_launch_and_the_five_icon_buttons_and_the_choice_is_kept(browser, base):
    page, problems = open_page(browser, base, "#/instances")
    page.locator('.cr-seg-item[data-value="list"]').click()
    page.wait_for_timeout(300)
    row = page.locator(".cr-irow").first
    assert row.locator(".cr-play").inner_text().strip() == "Launch"
    assert row.locator(".cr-irow-acts [data-key]").evaluate_all("(els) => els.map((e) => e.dataset.key)") == ["screenshots", "addons", "console", "folder", "delete"]
    assert page.locator(".cr-icreate").count() == 0
    page.evaluate("location.hash = '#/discover'")
    page.wait_for_timeout(500)
    page.evaluate("location.hash = '#/instances'")
    page.wait_for_selector(".cr-ilist", timeout=5000)
    page.wait_for_timeout(400)
    assert page.locator(".cr-ilist").get_attribute("data-view") == "list"      # ui.instances_view, saved by the app's own setting
    page.context.close()
    assert problems == []


def test_the_menu_has_crits_items_then_every_vortex_instance_feature(browser, base):
    page, problems = open_page(browser, base, "#/instances")
    page.locator(".cr-icard .cr-more-btn").first.click()
    page.wait_for_selector(".menu-item", timeout=5000)
    labels = page.locator(".menu-item").evaluate_all("(els) => els.map((e) => e.textContent.trim())")
    assert labels == ["Rename", "Change icon", "View addons", "Open console", "Open game folder", "Health", "Instance settings", "Worlds and servers", "Resource packs and shaders", "Mods and modpack", "Appearance", "Delete"]
    page.context.close()
    assert problems == []


def test_console_screenshots_and_addons_open_as_modals(browser, base):
    page, problems = open_page(browser, base, "#/instances", width=1289, height=798)
    page.locator(".cr-icard .cr-more-btn").first.click()
    page.locator(".menu-item", has_text="Open console").click()
    page.wait_for_selector("dialog.cr-modal-wide[open]", timeout=5000)
    dlg = page.locator("dialog.cr-modal-wide")
    assert "Console" in dlg.locator(".section-title").inner_text() and dlg.locator(".cr-modal-sub").inner_text() == "Not running"
    assert [b.inner_text().strip() for b in dlg.locator(".cr-modal-actions .cr-btn").all()] == ["Clear", "Copy"]
    page.wait_for_timeout(700)      # it grows from its opener first
    box = dlg.evaluate("(e) => { const r = e.getBoundingClientRect(); return [Math.round(r.left), Math.round(r.top), Math.round(r.width)]; }")
    assert abs(box[0] - 24) <= 1 and abs(box[1] - 24) <= 1 and abs(box[2] - 1241) <= 2      # Console.png: 1240 wide, 24 px in
    page.keyboard.press("Escape")
    page.wait_for_timeout(500)
    page.locator('.cr-icard [data-key="screenshots"]').first.click()
    page.wait_for_selector("dialog.cr-modal[open]", timeout=5000)
    assert "Screenshots" in page.locator("dialog.cr-modal .section-title").inner_text()
    page.keyboard.press("Escape")
    page.wait_for_timeout(500)
    page.locator('.cr-icard [data-key="mods"]').first.click()
    page.wait_for_selector(".cr-arow", timeout=5000)
    assert page.locator(".cr-atop .cr-seg-item").evaluate_all("(els) => els.map((e) => e.textContent.trim())") == ["Mods", "Resource packs", "Shaders"]
    assert page.locator(".cr-acount").inner_text() == "8 mods"
    page.locator(".cr-afilter").fill("quiet caves")
    page.wait_for_timeout(200)
    assert page.locator(".cr-arow").count() == 1 and page.locator(".cr-acount").inner_text() == "1 mod"
    page.locator(".cr-atop .cr-seg-item").nth(1).click()
    page.wait_for_timeout(500)
    assert "resource pack" in page.locator(".cr-acount").inner_text()
    page.context.close()
    assert problems == []


def test_the_version_view_marks_installed_compatible_and_incompatible_builds(browser, base):
    page, problems = open_page(browser, base, "#/instances")
    page.locator('.cr-icard [data-key="mods"]').first.click()
    page.wait_for_selector(".cr-arow [data-key=versions]", timeout=5000)
    page.locator(".cr-arow [data-key=versions]").first.click()
    page.wait_for_selector(".cr-vrow", timeout=5000)
    assert page.locator(".cr-vnote").inner_text().startswith("2 versions compatible with Fabric")
    assert page.locator(".cr-chip-bad").first.inner_text().startswith("Not for Minecraft")
    page.locator(".cr-vnote .cr-link").click()
    page.wait_for_timeout(200)
    assert page.locator(".cr-vrow.is-bad").count() == 0      # "Show compatible only"
    page.locator(".cr-vhead .cr-btn").click()
    page.wait_for_selector(".cr-arow", timeout=5000)
    page.context.close()
    assert problems == []


@pytest.mark.parametrize("item,needle", [("Health", "Health"), ("Instance settings", "Settings"), ("Worlds and servers", "Worlds"), ("Resource packs and shaders", "Resource"), ("Mods and modpack", "Mods"), ("Appearance", "Appearance")])
def test_vortex_instance_features_open_as_modals_without_the_instance_page_chrome(browser, base, item, needle):
    page, problems = open_page(browser, base, "#/instances")
    title = page.locator("#page-title").inner_text()
    page.locator(".cr-icard .cr-more-btn").first.click()
    page.locator(".menu-item", has_text=item).click()
    page.wait_for_selector("dialog.cr-modal-wide[open] .cr-feature :is(.inst-panel, #packs-panel) > *", timeout=8000)
    page.wait_for_timeout(500)
    dlg = page.locator("dialog.cr-modal-wide")
    assert item in dlg.locator(".section-title").inner_text()
    assert not page.evaluate(VISIBLE, "dialog .inst-plate") and not page.evaluate(VISIBLE, "dialog .inst-tabs")
    assert dlg.locator(".cr-feature").inner_text().strip()
    page.keyboard.press("Escape")
    page.wait_for_timeout(500)
    assert page.locator("#page-title").inner_text() == title and page.locator("dialog[open]").count() == 0
    page.context.close()
    assert problems == [], needle


def test_new_instance_is_vortexs_form_in_crits_card_and_creates_an_instance(browser, base):
    page, problems = open_page(browser, base, "#/instances")
    page.locator('.cr-pacts [data-key="new"]').click()
    page.wait_for_selector(".cr-newcard .dialog-body", timeout=5000)
    assert page.locator(".cr-newhead .cr-title").inner_text() == "New instance" and page.locator(".cr-newcard input[name=type]").count() == 3      # VortexMC's types, none dropped
    assert page.locator('.cr-client input').is_disabled() and not page.locator('.cr-client input').is_checked()      # the reference shows it, off
    assert page.locator(".cr-newcard .dialog-actions .btn-primary").is_visible()
    page.wait_for_selector(".cr-newcard .select-face, .cr-newcard select", timeout=5000)
    page.locator(".cr-newcard .dialog-actions .btn-primary").click()
    page.wait_for_selector(".cr-icard", timeout=8000)
    page.wait_for_timeout(500)
    assert page.evaluate("location.hash") == "#/instances" and page.locator(".cr-icard").count() == 4
    page.context.close()
    assert problems == []


def test_import_lists_sources_by_launcher_and_a_row_opens_the_review(browser, base):
    page, problems = open_page(browser, base, "#/instances?view=import")
    page.wait_for_selector(".cr-srow", timeout=5000)
    assert page.locator("#page-title").inner_text() == "Import" and page.locator(".cr-phead .cr-title").inner_text() == "Import"
    assert page.locator(".cr-overline").first.inner_text().lower().endswith("found")
    assert page.locator('.cr-pacts [data-key="folder"]').is_visible() and page.locator('.cr-pacts [data-key="rescan"]').is_visible()
    assert page.locator('[data-key="modpack"]').is_visible() and page.locator('[data-key="zip"]').is_visible()      # file imports keep a place here
    page.locator(".cr-srow:not([disabled])").first.click()
    page.wait_for_selector("dialog[open]", timeout=5000)
    page.context.close()
    assert problems == []


def test_old_instance_links_still_open_inside_the_shell(browser, base):
    page, problems = open_page(browser, base, "#/instance?id=seed-1")
    assert page.evaluate(VISIBLE, ".cr-rail") and page.locator(".page").count() >= 1 and page.evaluate(FITS)
    page.context.close()
    assert problems == []


def test_rename_and_change_icon_from_the_menu_show_in_the_card_and_the_rail(browser, base):
    page, problems = open_page(browser, base, "#/instances")
    first = page.locator(".cr-icard").first
    iid = first.get_attribute("data-id")
    first.locator(".cr-more-btn").click()
    page.locator(".menu-item", has_text="Rename").click()
    page.wait_for_selector("dialog [data-key=name-input]", timeout=5000)
    page.locator("dialog [data-key=name-input]").fill("Renamed pack")
    page.locator("dialog [data-key=name-save]").click()
    page.wait_for_timeout(800)
    assert page.locator(f'.cr-icard[data-id="{iid}"] .cr-iname').inner_text() == "Renamed pack"
    assert page.locator(f'.cr-rail-instances [data-id="{iid}"]').get_attribute("aria-label") == "Renamed pack"
    page.locator(f'.cr-icard[data-id="{iid}"] .cr-more-btn').click()
    page.locator(".menu-item", has_text="Change icon").click()
    page.wait_for_selector("dialog .icon-grid", timeout=5000)
    assert page.locator("dialog .icon-pick").count() == 28 and page.locator("dialog .icon-pick .block-icon").count() == 12      # 16 glyphs and 12 blocks
    page.locator('dialog .icon-pick[data-key="workbench"]').click()
    page.wait_for_timeout(800)
    assert page.locator(f'.cr-icard[data-id="{iid}"] .cr-tile .block-icon').count() == 1
    assert page.locator(f'.cr-rail-instances [data-id="{iid}"] .block-icon').count() == 1
    page.context.close()
    assert problems == []


def test_the_list_icon_tile_opens_the_picker_and_a_picture_can_be_used(browser, base):
    page, problems = open_page(browser, base, "#/instances")
    page.locator('.cr-seg-item[data-value="list"]').click()
    page.wait_for_timeout(300)
    page.locator('.cr-irow [data-key="icon"]').first.click()
    page.wait_for_selector("dialog .icon-grid", timeout=5000)
    page.locator('dialog [data-key="upload-icon"]').is_visible()
    png = "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNkYPhfDwAChwGA60e6kgAAAABJRU5ErkJggg=="
    page.evaluate("(d) => import('./js/api.js').then((m) => m.api.list_instances().then((r) => m.api.upload_instance_icon(r.instances[0].id, d)))", png)
    page.keyboard.press("Escape")
    page.wait_for_timeout(500)
    page.evaluate("location.hash = '#/discover'")
    page.wait_for_timeout(400)
    page.evaluate("location.hash = '#/instances'")
    page.wait_for_selector(".cr-irow", timeout=5000)
    assert page.locator('.cr-irow [data-key="icon"] img.instance-glyph').count() == 1
    page.context.close()
    assert problems == []


def test_every_layout_can_rename_and_change_the_icon_of_an_instance(browser, base):
    page, problems = _open(browser, base, "#/instances", query="layout=vortex")
    page.locator(".instance-card .inst-more").first.click()
    labels = page.locator(".menu-item").evaluate_all("(els) => els.map((e) => e.textContent.trim())")
    assert "Rename" in labels and "Change icon" in labels
    page.locator(".menu-item", has_text="Change icon").click()
    page.wait_for_selector("dialog .icon-pick", timeout=5000)
    page.locator('dialog .icon-pick[data-key="star"]').click()
    page.wait_for_timeout(900)
    assert page.locator(".instance-card .inst-glyph").count() == 1
    page.context.close()
    assert problems == []


def test_hints_appear_beside_the_control_not_over_the_next_card(browser, base):
    page, problems = open_page(browser, base, "#/instances")
    page.locator('.cr-seg-item[data-value="list"]').click()
    page.wait_for_timeout(300)
    btn = page.locator('.cr-irow [data-key="console"]').first
    box = btn.bounding_box()
    btn.hover()
    page.wait_for_selector(".cr-tip:not([hidden])", timeout=3000)
    tip = page.locator(".cr-tip").bounding_box()
    assert tip["y"] + tip["height"] > box["y"] and tip["y"] < box["y"] + box["height"]      # level with the button, so it cannot cover the row below
    assert tip["x"] >= box["x"] + box["width"] or tip["x"] + tip["width"] <= box["x"]
    assert page.locator(".cr-iname[title]").count() == 0
    page.context.close()
    assert problems == []


def test_addons_is_discover_with_crits_header_search_and_three_column_grid(browser, base):
    page, problems = open_page(browser, base, "#/discover")
    page.wait_for_selector(".content-card", timeout=8000)
    assert page.locator("#page-title").inner_text() == "Addons"
    assert page.evaluate("getComputedStyle(document.querySelector('.content-grid')).gridTemplateColumns.split(' ').length") == 3
    assert page.locator(".disc-target-host").is_visible() and page.locator(".disc .tabs .tab").count() == 5 and page.locator(".disc-filter-toggle").is_visible()
    assert not page.evaluate(VISIBLE, ".disc-filters")      # behind the Filters button
    page.locator(".disc-filter-toggle").click()
    assert page.evaluate(VISIBLE, ".disc-filters")
    assert page.evaluate(FITS)
    page.context.close()
    assert problems == []


@pytest.mark.parametrize("route,title,size", [("#/settings", "Settings", (880, 640)), ("#/accounts", "Accounts", None)])
def test_settings_and_accounts_open_as_modals_over_the_page_behind(browser, base, route, title, size):
    page, problems = open_page(browser, base, "#/instances", width=1373, height=853)
    page.evaluate("(h) => { location.hash = h; }", route)
    page.wait_for_selector("dialog.cr-modal[open] .cr-feature > *", timeout=8000)
    page.wait_for_timeout(700)
    assert page.locator("dialog.cr-modal .section-title").first.inner_text() == title
    assert page.evaluate("location.hash") == "#/instances" and page.locator(".cr-icard").count() == 3      # the page behind is back, the address too
    if size:
        box = page.locator("dialog.cr-modal").bounding_box()
        assert abs(box["width"] - size[0]) <= 2 and abs(box["height"] - size[1]) <= 2      # Settings.png: 880 x 640
        assert page.locator("dialog.cr-modal .set-nav-item").count() == 8      # Crit's pages hold every settings section
    page.keyboard.press("Escape")
    page.wait_for_timeout(500)
    assert page.locator("dialog[open]").count() == 0
    page.context.close()
    assert problems == []


def test_a_horizon_instance_opens_its_own_mod_manager_and_the_tile_is_not_a_browser_button(browser, base):
    page = browser.new_context(viewport={"width": 1373, "height": 853}).new_page()
    problems = []
    page.on("pageerror", lambda e: problems.append(str(e)))
    page.goto(f"{base}/index.dev.html?mock=1&seed=many&servers=seed&skin=0&layout=critlayout#/instances")
    page.wait_for_selector(".cr-icard", timeout=10000)
    card = page.locator('.cr-icard[data-id="seed-9"]')
    card.locator('[data-key="mods"]').click()
    page.wait_for_selector("dialog.cr-modal-wide[open] .cr-feature .inst-panel > *", timeout=8000)
    page.wait_for_timeout(800)
    text = page.locator("dialog.cr-modal-wide").inner_text()
    assert "Horizon instances do not use Fabric" not in text and page.locator("dialog.cr-modal-wide .toast").count() == 0
    assert page.locator("dialog.cr-modal-wide .cr-feature").inner_text().strip()      # the Horizon manager (or its Nightly note), not the Java list
    page.keyboard.press("Escape")
    page.wait_for_timeout(500)
    page.locator('.cr-seg-item[data-value="list"]').click()
    page.wait_for_timeout(300)
    assert page.evaluate("getComputedStyle(document.querySelector('.cr-tile-btn')).borderTopWidth") == "0px"
    assert problems == []


def test_browsing_horizon_mods_is_laid_out_in_full_width_cards(browser, base):
    page = browser.new_context(viewport={"width": 1373, "height": 853}).new_page()
    page.goto(f"{base}/index.dev.html?mock=1&seed=many&servers=seed&skin=0&layout=critlayout#/discover?instance=seed-9")
    page.wait_for_selector(".disc-horizon .content-card", timeout=10000)
    widths = page.locator(".disc-horizon .content-card").evaluate_all("(els) => els.map((e) => Math.round(e.getBoundingClientRect().width))")
    assert widths and min(widths) > 300      # not squeezed into a narrow column
    assert page.evaluate("document.documentElement.scrollWidth <= innerWidth")


def test_skins_page_has_the_player_card_the_catalog_my_skins_and_capes(browser, base):
    page, problems = open_page(browser, base, "#/skin")
    page.wait_for_selector(".skl-card", timeout=8000)
    assert page.locator(".cr-phead .cr-title").inner_text() == "Skins" and page.locator(".cr-skcard .cr-skname").inner_text()
    assert [b.inner_text() for b in page.locator(".skl-provider .skl-opt").all()] == ["LabyMod", "Critical"] and page.locator(".skl-grid .skl-card").count() == 6
    assert page.locator(".skl-grid .skl-card").first.locator(".skl-use").inner_text() == "Apply" and page.evaluate(FITS)
    page.locator(".skl-grid .skl-card").nth(1).locator(".skl-star").click()                    # save one to My skins
    page.locator('.skl-view .skl-opt[aria-checked="false"]').first.click()                      # My skins
    page.wait_for_selector(".skl-new")
    assert page.locator(".skl-grid .skl-card:not(.skl-new)").count() == 1 and page.evaluate("getComputedStyle(document.querySelector('.skl-provider')).display") == "none"
    page.locator(".skl-grid .skl-card:not(.skl-new) .skl-use").click()                           # Apply works for an offline profile
    page.wait_for_selector(".toast", timeout=4000)
    page.locator(".skl-tabs .skl-opt").nth(1).click()                                           # Capes: an offline profile wears a catalog cape
    page.wait_for_selector(".skl-capecard .skl-fig")
    assert page.locator(".skl-capecard").count() == 5 and page.locator(".skl-capecard.is-active").count() == 1
    page.locator(".skl-capecard").nth(2).locator(".skl-use").click()
    page.wait_for_selector(".skl-capecard:nth-child(3).is-active", timeout=4000)
    assert page.locator(".skl-capecard.is-active").count() == 1 and page.locator(".skl-capecard:nth-child(3) .skl-use").is_disabled()
    page.context.close()
    assert problems == []


def test_the_vortexmc_layout_skin_page_carries_the_same_library(browser, base):
    page, problems = _open(browser, base, "#/skin", query="layout=vortex&")
    page.wait_for_selector(".skin-library .skl-card", timeout=8000)
    assert page.locator(".skin-library .skl-provider .skl-opt").count() == 2 and page.locator(".skin-library .skl-grid .skl-card").count() == 6
    page.context.close()
    assert problems == []
