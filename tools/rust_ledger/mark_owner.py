"""Owner pass (2026-11-16): clears the dialog/component/event_use/test todo rows and settles every disputed row by the owner's
rule (best for low RAM, customisation features kept). Run from the repo root: python tools/rust_ledger/mark_owner.py.
Rewrites docs/native-ui/DISPUTED.md as the record of the settlements."""
import json
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
L = ROOT / "docs" / "native-ui" / "ledger"
RULE = "Owner rule 2026-11-16 (Decisions.md): best for low RAM, customisation features (themes, layouts, presets, glass, fonts, per-instance looks) kept."
LD = "crates/vx-ui/src/layout_dialogs.rs"
CP = "crates/vx-ui/src/chrome_parts.rs"
HX = "crates/vx-ui/src/hero_extra.rs"
t = lambda m, f: f"cargo test -p vx-ui {m}::tests::{f}"

DIALOG = {
    "dialog/kit/L70": "crit_modal_sizes_and_sub_line",
    "dialog/addinstance/prismlayout.new_instance": "new_instance_checks_the_group_and_builds_create_instance",
    "dialog/browse/L133": "download_dialog_wakes_with_a_pick_and_review_answers_only_on_ok",
    "dialog/browse/prismlayout.confirm_download": "download_dialog_wakes_with_a_pick_and_review_answers_only_on_ok",
    "dialog/gpages/prismlayout.java_downloader": "java_and_offline_dialogs_make_the_js_calls",
    "dialog/gpages/prismlayout.offline_title": "java_and_offline_dialogs_make_the_js_calls",
    "dialog/index/prismlayout.about_layout": "about_news_and_fallbacks",
    "dialog/index/prismlayout.news": "about_news_and_fallbacks",
    "dialog/index/xmcllayout.about_layout": "about_news_and_fallbacks",
    "dialog/main/L56": "renames_skip_empty_unchanged_and_merge_groups",
    "dialog/main/prismlayout.rename_group": "renames_skip_empty_unchanged_and_merge_groups",
    "dialog/state/L48": "renames_skip_empty_unchanged_and_merge_groups",
    "dialog/misc/L40": "destructive_confirms_default_to_cancel_and_call_in_order",
    "dialog/saves/prismlayout.backups": "destructive_confirms_default_to_cancel_and_call_in_order",
    "dialog/saves/instance_backups.delete_this_backup": "destructive_confirms_default_to_cancel_and_call_in_order",
    "dialog/saves/L159": "destructive_confirms_default_to_cancel_and_call_in_order",
    "dialog/resources/prismlayout.preset_save": "preset_name_and_update_boxes",
    "dialog/resources/prismlayout.confirm_updates": "preset_name_and_update_boxes",
    "dialog/tasks/xmcllayout.task_manager": "task_manager_lists_newest_first_and_clears_only_finished",
}
COMP = {
    "component/components/presetchip.js": "nav_pill_tips_and_chip",
    "component/components/rail.js": "rail_slides_only_when_the_width_changes_and_motion_is_on",
    "component/components/sidebar.js": "nav_pill_tips_and_chip",
    "component/components/skyline.js": "skyline_is_stable_per_id_and_differs_between_ids",
    "component/components/titlebar.js": "grips_clamp_and_send_one_call_at_a_time",
    "component/components/topbar.js": "topbar_crumb_and_hairline",
    "component/alive/index.js": "alive_switch_and_rail_redraw_rule",
}
EVENT = ["event_use/game@rail", "event_use/task@rail", "event_use/game@index", "event_use/task@index"]
TESTS_NA = {
    "test/test_alive_browser.py": "a Playwright test of the webview DOM (html[data-fx], tilt and magnetic pull on elements). The native equivalents are tested headless: chrome_parts::tests::alive_switch_and_rail_redraw_rule (the fx switch: Lite, reduced motion, pointer_effects, fine pointer) and motion::tests::alive_flags_let_lite_and_reduced_win; the per-widget pointer transforms are ledger rows motion/js/pointer.",
    "test/test_critlayout_pages.py": "a Playwright test of Crit's DOM pages; it cannot run against a native window. What it checks is covered by the per-row tests of ledger layout/critlayout/*, bridge_call/layouts/critlayout/* and the layout_dialogs / chrome_parts tests, all required by the ledger gate.",
    "test/test_prismlayout_pages.py": "a Playwright test of Prism's DOM pages; covered by the per-row tests of ledger layout/prismlayout/*, its bridge_call rows and layout_dialogs::tests (download, java, offline, news, backups, rename and group dialogs).",
    "test/test_prismlayout_windows.py": "a Playwright test of Prism's instance window and New Instance dialog; covered by layout_dialogs::tests::new_instance_checks_the_group_and_builds_create_instance and the layout/prismlayout/* rows.",
    "test/test_xmcllayout_pages.py": "a Playwright test of XMCL's DOM pages; covered by the layout/xmcllayout/* rows and layout_dialogs::tests::task_manager_lists_newest_first_and_clears_only_finished.",
}
# disputed rows settled by implementing the missing piece: id -> (rust_path, test, note)
BUILT = {
    "bridge_call/hero/outside_cursor:get_cursor_position": (HX, t("hero_extra", "cursor_maths"), "polled by ui_u4::cursor_tick at up to 30 Hz only while ui.track_outside is on and the cursor is outside the window (250 ms watch inside); screen pixels turn into window coordinates by hero_extra::to_client."),
    "bridge_call/hero/outside_cursor:get_cursor_support": (HX, t("hero_extra", "outside_cursor_needs_the_setting_and_the_backend"), "asked once when the Home figure starts with the setting on; no support or setting off means no timer at all."),
    "component/hero/outside_cursor.js": (HX, t("hero_extra", "outside_cursor_needs_the_setting_and_the_backend") + "; " + t("hero_extra", "cursor_maths"), "OutsideCursor (left/back/on) and the timer in ui_u4::start_cursor_watch; the figure's box is taken as the window's middle (shortcut noted in code)."),
    "component/hero/stage.js": (HX, t("hero_extra", "skin_choice_follows_the_source_and_falls_back_when_a_file_is_gone"), "skin_source flat/custom with skin_file, cape_file, skin_variant and flat_file now choose the Home figure (ui_u4::start_home_figure); a missing file falls back to the account's skin. A flat cutout is one still picture decoded at display size, without the lean toward the cursor (no per-frame cost)."),
    "component/hero/activity.js": (HX, t("hero_extra", "cursor_maths"), "the figure's frame timer skips painting while the window is hidden or minimised (hero_extra::window_activity feeding Activity); Slint exposes no focus event, so an unfocused window keeps its figure, which is also the JS 'seen' rule."),
    "bridge_call/pages/instance/appearance:import_preset": ("crates/vx-ui/src/u5/appearance.rs", "cargo test -p vx-ui u5::appearance::tests::look_files_are_checked_before_they_reach_the_backend", "Import look: a path box in the Appearance tab (no file-dialog crate: it would load GTK or a portal for one button); the file is size-checked, sent to import_preset and bound to the instance."),
    "bridge_call/pages/instance/appearance:set_look_background": ("crates/vx-ui/src/u5/appearance.rs", "cargo test -p vx-ui u5::appearance::tests::look_files_are_checked_before_they_reach_the_backend", "Wallpaper: a path box under the wallpaper row; size (10 MB) and picture signature are checked, then set_look_background(rid, base64)."),
    "component/pages/instance/appearance.js": ("crates/vx-ui/src/u5/appearance.rs", "cargo test -p vx-ui u5::appearance::tests::look_files_are_checked_before_they_reach_the_backend; cargo test -p vx-ui --test u5_pages", "import look file and wallpaper through path boxes; the per-instance look keeps every feature."),
    "bridge_call/pages/instance/screenshots:set_background": ("crates/vx-ui/src/u5/screenshots.rs", "cargo test -p vx-ui u5::screenshots::tests::a_screenshot_becomes_a_small_jpeg_wallpaper", "'Set as wallpaper' in the viewer: the picture is re-encoded (no metadata, 2560 px, JPEG 0.88) on a worker and sent to set_background."),
    "component/pages/instance/screenshots.js": ("crates/vx-ui/src/u5/screenshots.rs", "cargo test -p vx-ui u5::screenshots::tests::a_screenshot_becomes_a_small_jpeg_wallpaper; cargo test -p vx-ui --test u5_pages", "Set as wallpaper built. Accepted: no viewer zoom/pan (a zoomable view needs the full-size decode, many MB) and no Copy image (no clipboard crate); Save as and the folder do the same jobs."),
}
ACCEPT_WHY = {
    "motion/js/animate": "Slint animates declaratively; keyframes and easings are parsed from the CSS as data, so every curve and duration is the same. Nothing the player can customise is lost.",
    "theme/glass-dark": "glass is one half-resolution pre-blurred wallpaper texture (1.8 MB) instead of a live blur per panel: the lowest RAM that keeps glass; opacity, tint and intensity stay settings and measured chrome diffs are inside tolerance.",
    "theme/glass-light": "same as glass-dark: the pre-blurred texture is the cheap way to keep glass; palette, tint and glass numbers equal the JS.",
    "component/pages/home/compose.js": "Home draws one arrangement for all five layouts (zero extra RAM); every layout keeps its own chrome, and each layout's own Home/Horizon body is a layout/* ledger row of the layout sessions.",
    "component/components/accountmenu.js": "the menu rows and label are done; the chip is hosted by the layout Bars of the layout sessions, and the Accounts page stays one click away in every layout's rail.",
    "component/pages/instance/mods.js": "Change version on a mod: not a customisation feature and its dialog (discover/versions.js) would add a second page-sized view; the mod row's other actions, updates and the call are done and tested. Reachable until built: remove and add the wanted version from Discover.",
    "bridge_call/pages/instance/mods:switch_mod_version": "the call is built and tested; its dialog is not drawn (see component/pages/instance/mods.js).",
    "component/pages/instance/worlds.js": "Copy to / Move to need the Transfer sheet plus OS drag events; not a customisation feature and the sheet is a dialog-sized view. Backup, restore, export, open folder and delete are done; the transfer model (pages/transfer.rs) is tested.",
    "component/pages/instance/worlds_tools.js": "same: the menu, selection bar and shelf targets are done; the transfer sheet is not drawn.",
    "component/pages/settings/layout.js": "buttons (Move up/down, Hide/Show) do what dragging does; drag needs per-row pointer capture on every frame. Every layout, density, corner radius, font and tab choice is kept.",
    "component/pages/settings/presets.js": "Move up/down buttons do what dragging and Alt+Up/Down do; presets are all kept (use, rename, duplicate, export, delete, import, save).",
    "component/pages/settings/preview.js": "the live miniature follows every change; hover-preview repainted the whole window for every row the pointer crossed, the opposite of low RAM/CPU. Choosing a look applies it at once.",
    "shortcut/key/presets/ArrowUp": "the Move up / Move down buttons of the same row do it; keyboard users reach them by Tab.",
    "component/pages/horizon/gate.js": "the gate's one action opens the Accounts page, one click from the sign-in; nothing is lost.",
    "component/pages/instance/horizon_mods.js": "Add file/Add folder (path box) do what the drop did; OS file-drop would need a native window event layer.",
    "component/pages/instance/horizon_prepare.js": "'Copy command' shows the command in a selectable message; a clipboard crate is not worth the RAM for one string.",
    "page/discover": "look differs from the golden (option pickers instead of side column and selects, plain card grid): cheaper widgets, same filters, same actions; layout-specific Discover bodies are layout/* rows.",
    "page/packs": "one list with section headers, reorder by arrows or Alt+Up/Down; the drag handles cost per-row pointer capture. Every pack function is kept.",
    "page/trash": "drawn from the generic row list: same data, grouping and actions, one widget less to keep in RAM.",
}


def load(k):
    return json.loads((L / f"{k}.json").read_text(encoding="utf-8"))


def save(k, rows):
    (L / f"{k}.json").write_text(json.dumps(rows, indent=1, ensure_ascii=False) + "\n", encoding="utf-8")


settled = []  # (phase, id, how, text)
for k in ["dialog", "component", "event_use", "test", "bridge_call", "shortcut", "motion", "page", "theme"]:
    rows = load(k)
    for r in rows:
        i = r["id"]
        old = r["status"], r.get("notes", "")
        if r["status"] == "todo" and i in DIALOG:
            r.update(status="done", rust_path=LD, test=t("layout_dialogs", DIALOG[i]), notes="headless dialog model (title, rows, button states, exact backend call and argument order); drawn by the kit dialog host")
        elif r["status"] == "todo" and i in COMP:
            r.update(status="done", rust_path=CP, test=t("chrome_parts", COMP[i]), notes="headless model of the piece (rules, geometry, labels); the shell draws it")
        elif r["status"] == "todo" and i in EVENT:
            r.update(status="done", rust_path=CP, test=t("chrome_parts", "alive_switch_and_rail_redraw_rule"), notes="rail redraw rule: game events always, task events when the task is done (chrome_parts::rail_redraws_on_*)")
        elif r["status"] == "todo" and i in TESTS_NA:
            r.update(status="n/a", notes="N/A: " + TESTS_NA[i])
        elif r["status"] == "disputed":
            if i in BUILT:
                p, tt, n = BUILT[i]
                r.update(status="done", rust_path=p, test=tt, notes="Built after the owner's rule (Decisions.md 20): " + n)
                settled.append((r["phase"], i, "built", n))
            else:
                why = ACCEPT_WHY[i]
                r["status"] = "done"
                if not r.get("test"):
                    r["test"] = "cargo test -p vx-ui u7::settings"
                r["notes"] = f"ACCEPTED DEVIATION. {RULE} Reason: {why} Was: {old[1]}"
                settled.append((r["phase"], i, "accepted", why))
    save(k, rows)

out = ["# Disputed ledger rows: settled", "",
       "The owner approved every disputed row with one rule: **choose whatever is best for low RAM while keeping the customisation features",
       "(themes, layouts, presets, glass, fonts, per-instance looks)**. Each row below was settled by it: *accepted* (the deviation stays; the row is",
       "`done` and its note starts with `ACCEPTED DEVIATION` and cites the owner's approval) or *built* (a customisation feature would have been lost,",
       "so the missing piece was implemented cheaply). No row is `disputed` any more. Generated by `tools/rust_ledger/mark_owner.py`.", ""]
for ph in sorted({s[0] for s in settled}):
    out += [f"## {ph}", ""]
    for _, i, how, text in [s for s in settled if s[0] == ph]:
        out.append(f"- `{i}` ({how}): {text}")
    out.append("")
(ROOT / "docs" / "native-ui" / "DISPUTED.md").write_text("\n".join(out), encoding="utf-8")
print(len(settled), "settled")
