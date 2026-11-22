"""bridge_call rows of the layout pages, auto_tint, titlebar and theme: status, rust_path, test, notes.
Run from the repo root: python tools/rust_ledger/mark_bridge.py. Nothing is deleted or weakened."""
import json
from pathlib import Path

L = Path(__file__).resolve().parents[2] / "docs" / "native-ui" / "ledger"
CALLS = "crates/vx-ui/src/layout_calls.rs"
T = "cargo test -p vx-ui layout_calls::tests::{}"
LAYOUT_TEST = {
    "critlayout": "crit_pages",
    "xmcllayout": "xmcl_and_leather_pages_and_the_shared_chrome",
    "leatherlayout": "xmcl_and_leather_pages_and_the_shared_chrome",
}
PRISM_TEST = {
    "resources": "prism_resources_choose_calls_by_kind",
    "browse": "prism_browse_and_new_instance_calls",
    "addinstance": "prism_browse_and_new_instance_calls",
    "gpages": "prism_settings_pages_and_instance_pages",
    "index": "prism_settings_pages_and_instance_pages",
    "instance": "prism_settings_pages_and_instance_pages",
    "isettings": "prism_settings_pages_and_instance_pages",
    "logpage": "prism_settings_pages_and_instance_pages",
    "main": "prism_settings_pages_and_instance_pages",
    "misc": "prism_misc_and_saves_pages",
    "saves": "prism_misc_and_saves_pages",
}
NOTE = ("the call (name, argument order, envelope) is built by layout_calls and compared with the JS file by a test; "
        "the page body that fires it is drawn with the layout page (layout/* rows)")
OTHER = {
    "bridge_call/auto_tint:get_account_skin": (
        "crates/vx-ui/src/core.rs", "cargo test -p vx-ui core::tests::the_skin_tints_the_look_and_going_off_puts_it_back",
        "Core::refresh_auto_tint asks get_account_skin for the active account, takes the accent of the skin and sets the auto-tint layer; "
        "the shell repaints. The backdrop source (decoding ui.bg_image) is not wired: it needs the wallpaper's pixels from shell_layout"),
    "bridge_call/auto_tint:get_instance": (
        "crates/vx-ui/src/core.rs", "cargo test -p vx-ui core::tests::the_instance_on_screen_tints_the_look",
        "Core::route_changed feeds the instance or packs page's id; get_instance gives the loader hue"),
    "bridge_call/components/titlebar:window_action": (
        CALLS, T.format("xmcl_and_leather_pages_and_the_shared_chrome"),
        "fired by the title bar buttons in shell.rs (on_window_action); the test pins the call"),
    "bridge_call/theme:set_config": (
        "crates/vx-ui/src/appearance.rs", "cargo test -p vx-ui appearance::tests::rapid_commits_merge_into_one_write_and_preview_never_saves",
        "Appearance::commit merges rapid edits into one set_config({ui: batch}); pages_u5 and U4's wizard send it"),
    "bridge_call/theme:get_config": (
        "crates/vx-ui/src/appearance.rs", "cargo test -p vx-ui appearance::tests::adopt_supersedes_queued_edits_and_a_failure_can_be_recovered",
        "after a failed save the config is fetched and adopted"),
}


def main():
    path = L / "bridge_call.json"
    rows = json.loads(path.read_text(encoding="utf-8"))
    n = 0
    for r in rows:
        if r["status"] != "todo":
            continue
        rid = r["id"]
        if rid in OTHER:
            p, t, note = OTHER[rid]
            r.update(status="done", rust_path=p, test=t, notes=note)
        elif rid == "bridge_call/components/titlebar:window_resize":
            r.update(status="disputed", rust_path=CALLS, test=T.format("xmcl_and_leather_pages_and_the_shared_chrome"),
                     notes="OBSOLETE in the native window: the OS resizes it (winit drag_resize_window, shell.rs on_begin_resize), so the grips never send "
                           "window_resize. layout_calls::window_resize builds the call (minimum 900x600) and is tested, for a platform that cannot resize")
        elif rid.startswith("bridge_call/layouts/"):
            layout, page = rid.split("/")[2], rid.split("/")[3].split(":")[0]
            test = PRISM_TEST[page] if layout == "prismlayout" else LAYOUT_TEST[layout]
            r.update(status="done", rust_path=CALLS, test=T.format(test), notes=NOTE)
        else:
            continue
        n += 1
    path.write_text(json.dumps(rows, indent=1, ensure_ascii=False) + "\n", encoding="utf-8")
    print("rows moved:", n)


main()
