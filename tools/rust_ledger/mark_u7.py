"""U7 ledger rows: sets status, rust_path, test and notes on the Settings / Design / Security / health / data-folder rows
(docs/native-ui/ledger). Run from the repo root: python tools/rust_ledger/mark_u7.py.
Rows with a missing piece become `disputed` with the piece named (same convention as U5); none is deleted or weakened."""
import json
import re
from pathlib import Path

L = Path(__file__).resolve().parents[2] / "docs" / "native-ui" / "ledger"
SRC = "crates/vx-ui/src/u7/{}.rs"
GLUE = "crates/vx-ui/src/pages_u7/mod.rs"
T = "cargo test -p vx-ui u7::{}"
PAGES = "cargo test -p vx-ui --test u7_pages"

# settings/<file>.js -> (u7 module, test filter)
SETTINGS = {
    "about": "settings", "background": "settings", "hero": "settings", "java": "settings", "launcher": "settings",
    "layout": "settings", "motion": "settings", "presets": "settings", "sections": "settings", "setup": "settings",
    "skin_source": "settings", "storage": "settings", "storage_usage": "settings", "theme": "settings", "updates": "updates",
    "preview": "settings",
}
SECTION_TEST = {"updates": "updates", "setup": "datafolder"}
TODO = {
    "component/pages/settings/presets.js": "the six built-in looks and the player's own, use, rename, duplicate, export, delete, import, save and Move up/down are done and tested; drag-to-reorder and Alt+Up/Down on a row are not (the sheet rows take no drag or row key events yet)",
    "component/pages/settings/layout.js": "layout choice, navigation, compact rail, title bar, density, corner radius, font and the tab order and visibility (Move up/down, Hide/Show) are done and tested; drag-to-reorder of the tab rows is not (buttons do the same)",
    "component/pages/settings/preview.js": "the live miniature (lookPreview) is drawn with the live tokens and follows every change; hoverLook (pointing at a preset or theme repaints the whole app until the pointer leaves) is not: the sheet rows have no hover events",
    "shortcut/key/presets/ArrowUp": "Alt+Up / Alt+Down on a user preset moves it: the Move up / Move down buttons of the same row do it; the key needs a focused row with key events in the sheet (U9 keyboard pass)",
}
DESIGN_NOTE = "the gallery is a sheet of the same inventory (tokens read live with contrast numbers, every block title and note, sample controls in each state); the pixel gallery of the widgets is U2's gallery.slint (Decisions.md: Design page)"


def load(kind):
    return json.loads((L / f"{kind}.json").read_text(encoding="utf-8"))


def save(kind, rows):
    (L / f"{kind}.json").write_text(json.dumps(rows, indent=1, ensure_ascii=False) + "\n", encoding="utf-8")


def done(r, path, test, notes=None):
    r.update(status="done", rust_path=path, test=test, notes=notes if notes is not None else r.get("notes"))


def main():
    n = {"done": 0, "todo": 0}
    mark = lambda r, ok: n.__setitem__("done" if ok else "todo", n["done" if ok else "todo"] + 1)

    # ---- components
    rows = load("component")
    for r in rows:
        i = r["id"]
        if i in TODO:
            r.update(status="disputed", rust_path=SRC.format("settings"), test=T.format("settings") + "; " + PAGES, notes="DISPUTED (needs a human or the U9 input pass): " + TODO[i])
            mark(r, False)
            continue
        m = re.match(r"component/pages/settings/(\w+)\.js", i)
        if m and r["phase"] == "U7":
            mod = SETTINGS[m.group(1)]
            extra = {"setup": "; " + T.format("datafolder")}.get(m.group(1), "")
            done(r, SRC.format(mod), T.format(mod) + extra + "; " + PAGES)
            mark(r, True)
            continue
        if i.startswith("component/pages/design/"):
            done(r, SRC.format("design"), T.format("design") + "; " + PAGES, DESIGN_NOTE)
            mark(r, True)
            continue
        if i.startswith("component/pages/security/"):
            done(r, SRC.format("security"), T.format("security") + "; " + PAGES)
            mark(r, True)
            continue
        if i == "component/components/datafolder.js":
            done(r, SRC.format("datafolder"), T.format("datafolder") + "; " + PAGES)
        elif i == "component/components/health.js":
            done(r, SRC.format("health"), T.format("health") + "; cargo test -p vx-ui u5::health", "severity words, fixes and Undo are U5's (u5/health.rs, shared); the re-check rounds after a job ends are u7/health.rs; the badge is the store's `health` map")
        elif i == "component/components/safemode.js":
            done(r, "crates/vx-ui/src/u5/health.rs", "cargo test -p vx-ui u5::health::tests::safe_mode_copy", "the confirmation and the call are U5's (u5/health.rs, pages_u5/dialogs.rs); the same wording serves every caller")
        elif i in ("component/components/theme_editor.js", "component/components/theme_editor_fields.js"):
            done(r, SRC.format("lab"), T.format("lab") + "; " + PAGES, "the editor is a dialog over the page (the JS panel sat beside the UI): every change previews on the whole window, Save / Save as new / Reset, closing puts the look back; Decisions.md")
        else:
            continue
        mark(r, True)
    save("component", rows)

    # ---- pages and routes
    for kind in ("page", "route"):
        rows = load(kind)
        for r in rows:
            if r["id"].split("/")[-1] in ("settings", "design", "security", "themelab") and r["phase"] in ("U7", "U3"):
                done(r, GLUE, PAGES + "; " + T.format("sections"))
                mark(r, True)
        save(kind, rows)

    # ---- setting controls (the 44 keys): the test table asserts every one
    rows = load("setting_control")
    for r in rows:
        if r["phase"] != "U7":
            continue
        ctl = r["id"].split("/")[-1]
        note = None
        if ctl == "select" and r["id"] in ("setting_control/java/select", "setting_control/sections/select"):
            note = "not a control: store.select (reload the Java list when an install finishes / redraw a live section on a look change); u7::settings::java_installs_done and look_key"
        if ctl == "set-search":
            note = "the search box: u7::sections::search and the page test"
        done(r, SRC.format("settings"), "cargo test -p vx-ui u7::settings::tests::controls_write_the_same_keys; " + PAGES, note)
        mark(r, True)
    save("setting_control", rows)

    # ---- dialogs
    rows = load("dialog")
    for r in rows:
        if r["phase"] != "U7":
            continue
        i = r["id"]
        if i.startswith("dialog/health/"):
            done(r, "crates/vx-ui/src/pages_u5/dialogs.rs", "cargo test -p vx-ui --test u5_pages", "launch-anyway dialog: U5's, shared")
        elif i.startswith("dialog/safemode/"):
            done(r, "crates/vx-ui/src/u5/health.rs", "cargo test -p vx-ui u5::health::tests::safe_mode_copy")
        elif i.startswith(("dialog/overlays/", "dialog/shell/")):
            done(r, SRC.format("design"), T.format("design::tests::the_samples_open_their_dialogs_and_toasts"))
        elif i.startswith(("dialog/audit/", "dialog/data/")):
            done(r, SRC.format("security"), T.format("security") + "; " + PAGES)
        elif i.startswith("dialog/updates/"):
            done(r, SRC.format("updates"), T.format("updates"))
        else:  # presets, theme
            done(r, SRC.format("settings"), T.format("settings::tests::dialogs_for_names_and_the_one_click_flows") + "; " + T.format("settings::tests::presets_use_move_rename_delete_with_the_engines_rules"))
        mark(r, True)
    save("dialog", rows)

    # ---- events
    rows = load("event_use")
    for r in rows:
        if r["phase"] != "U7":
            continue
        if "@health" in r["id"]:
            done(r, SRC.format("health"), T.format("health") + "; cargo test -p vx-ui --test u5_pages", "`health` keeps store.health current (pages_u5::events); `task` drives the re-check rounds (pages_u7::init)")
        else:
            done(r, GLUE, PAGES + " (backend events reach the sheet)")
        mark(r, True)
    save("event_use", rows)

    # ---- shortcut
    rows = load("shortcut")
    for r in rows:
        if r["phase"] in ("U7", "U3") and r["id"] in TODO:
            r.update(status="disputed", rust_path=SRC.format("settings"), test=None, notes="DISPUTED (needs a human or the U9 input pass): " + TODO[r["id"]])
            mark(r, False)
        elif r["id"] == "shortcut/key/theme_editor/Escape":
            done(r, GLUE, PAGES + " (closing the editor dialog restores the look)", "Escape closes the dialog; the on-close hook puts the saved look back")
            mark(r, True)
    save("shortcut", rows)

    # ---- bridge calls: the name and argument order are asserted against the JS by the calls_match_the_js tests
    rows = load("bridge_call")
    for r in rows:
        if r["phase"] != "U7":
            continue
        src = r["id"].split("/", 1)[1]
        if src.startswith("components/health:") or src.startswith("components/safemode:"):
            done(r, "crates/vx-ui/src/u5/health.rs", "cargo test -p vx-ui u5::health; " + T.format("health"))
        elif src.startswith("components/datafolder:"):
            done(r, SRC.format("datafolder"), T.format("datafolder::tests::calls_match_the_js"))
        elif src.startswith("pages/security"):
            done(r, SRC.format("security"), T.format("security::tests::calls_match_the_js"))
        elif src.startswith("pages/settings/updates:"):
            done(r, SRC.format("updates"), T.format("updates::tests::calls_match_the_js"))
        else:
            done(r, SRC.format("settings"), T.format("settings::tests::calls_match_the_js") + "; " + T.format("settings::tests::subpages_load_what_the_js_loaded"))
        mark(r, True)
    save("bridge_call", rows)
    print(n)


main()
