"""U5 ledger rows: sets status, rust_path, test and notes on the Instances / Instance page rows (docs/native-ui/ledger).
Run from the repo root: python tools/rust_ledger/mark_u5.py. Rows with a missing piece stay `todo` with the piece named."""
import json
from pathlib import Path

L = Path(__file__).resolve().parents[2] / "docs" / "native-ui" / "ledger"
SRC = "crates/vx-ui/src/u5/{}.rs"
GLUE = "crates/vx-ui/src/pages_u5/"
T = "cargo test -p vx-ui u5::{}"
PAGES = "cargo test -p vx-ui --test u5_pages"

# file stem under pages/instance(s) -> u5 module
MOD = {
    "appearance": "appearance", "backups": "backups", "console": "console", "content": "content", "export": "export",
    "fastmods": "fastmods", "header": "header", "issues": "issues", "loader": "loader", "modpack": "modpack", "mods": "mods",
    "mods_row": "mods", "overview": "overview", "performance": "performance", "repair": "repair", "screenshots": "screenshots",
    "servers": "servers", "settings": "settings", "shots_data": "screenshots", "shots_thumbs": "screenshots", "views": "views",
    "worlds": "worlds", "instance": "loader", "instances": "instances", "worlds_tools": "worlds", "card": "card", "fast": "new_instance", "new": "new_instance", "query": "query",
}
TODO_NOTES = {
    "worlds.js": "Copy to / Move to open the Transfer sheet (components/transfer_sheet.js, U6) and the drag-onto-an-instance shelf needs drag events: the menu, selection, backup, folder, trash with Undo and the world list are done; the two transfer actions show only a notice",
    "worlds_tools.js": "menu rules, selection bar and shelf targets are done and tested; the drop shelf needs OS drag events and Copy/Move need the Transfer sheet (U6)",
    "mods.js": "turning on/off, remove, update, update all, check, Undo, filter, chips and the 300-row window are done; Change version opens discover/versions.js (U6), so it still shows only a notice",
    "appearance.js": "custom look on/off, mode, accent, rounded corners, font, scale, per-instance preset and export are done; importing a look file and choosing a wallpaper need the native file dialog (ADR: not built yet)",
    "screenshots.js": "list, filter, sort, windowed grid, selection, delete with Undo, export, viewer with prev/next/save as/delete and the thumbnail queue are done; the viewer has no zoom or pan yet and Copy image and Use as background are missing",
    "lazy.js": None,
}


def load(kind):
    return json.loads((L / f"{kind}.json").read_text(encoding="utf-8"))


def save(kind, rows):
    (L / f"{kind}.json").write_text(json.dumps(rows, indent=1, ensure_ascii=False) + "\n", encoding="utf-8")


def stem(row_id):
    return row_id.split("/")[-1].split(":")[0].replace(".js", "")


def main():
    n = {"done": 0, "todo": 0, "n/a": 0}
    rows = load("component")
    for r in rows:
        if r["phase"] != "U5":
            continue
        s = stem(r["id"])
        fname = s + ".js"
        if s in ("console_feed", "console_store"):
            mod = "console"
        elif s == "lazy":
            r.update(status="n/a", rust_path=None, test=None, notes="N/A: lazy.js splits code so New instance and Import load on first click; the native binary has no chunks, the dialogs are plain functions (u5/new_instance.rs)")
            n["n/a"] += 1
            continue
        else:
            mod = MOD[s]
        r["rust_path"] = SRC.format(mod)
        r["test"] = T.format(mod) + "; " + PAGES
        if fname in TODO_NOTES:
            r["status"], r["notes"] = "todo", TODO_NOTES[fname]
            n["todo"] += 1
        else:
            r["status"] = "done"
            n["done"] += 1
            extra = {
                "mods_row.js": "row text, badges and provenance in u5/mods.rs; the jar picture is read by vx_content::mods::icons::jar_icon and decoded at 64 px (u5/pics.rs)",
                "shots_thumbs.js": "thumbnails: two jobs at a time, skipped when the tile scrolled away, bounded cache (u5/screenshots.rs ThumbQueue, TileCache); decode and the JPEG copy for put_screenshot_thumb in u5/pics.rs",
                "console.js": "bounded buffer (5000 lines), virtual list of 20 px lines, level filter, search, follow, export, crash banner with Safe mode",
                "console_feed.js": "feed and merge by seq, replay after a hole, restart detection; no timers inside, the page's 1 s pass resyncs",
                "overview.js": "tiles, health card, details; the now panel's three states are modelled here (home/status_panel.js is U4)",
            }.get(fname)
            if extra:
                r["notes"] = extra
    save("component", rows)

    rows = load("bridge_call")
    todo_calls = {"pages/instance/appearance:import_preset", "pages/instance/appearance:set_look_background", "pages/instance/screenshots:set_background", "pages/instance/mods:switch_mod_version"}
    for r in rows:
        if r["phase"] != "U5":
            continue
        key = r["id"].split("bridge_call/")[1]
        s = stem(key.split(":")[0])
        mod = "console" if s in ("console_store",) else MOD[s]
        r["rust_path"] = SRC.format(mod)
        r["test"] = T.format(mod)
        if key in todo_calls:
            r["status"], r["notes"] = "todo", "the call is built and tested; the screen that makes it is a todo component row"
            n["todo"] += 1
        else:
            r["status"] = "done"
            n["done"] += 1
    save("bridge_call", rows)

    rows = load("dialog")
    for r in rows:
        if r["phase"] != "U5":
            continue
        s = stem(r["id"].split("dialog/")[1].split("/")[0] + ".js")
        mod = {"new": "new_instance", "backups": "backups", "export": "export", "fastmods": "fastmods", "issues": "issues", "loader": "loader", "repair": "repair", "servers": "servers"}[s]
        r.update(status="done", rust_path=SRC.format(mod) + "; " + GLUE + "dialogs.rs", test=T.format(mod) + "; " + PAGES, notes="one generic form dialog (ui/instances.slint U5Dialog) carries the fields and buttons the model names")
        n["done"] += 1
    save("dialog", rows)

    for kind, note in (("page", "pages drawn from ui/instances.slint; gaps are the todo component rows"), ("route", "route ids and parents are the U1 router table; the page mounts through pages_u5::navigated")):
        rows = load(kind)
        for r in rows:
            if r["phase"] == "U5":
                r.update(status="done", rust_path="crates/vx-ui/src/pages_u5/; crates/vx-ui/ui/instances.slint", test=PAGES + "; cargo test -p vx-ui u5::views", notes=note)
                n["done"] += 1
        save(kind, rows)

    rows = load("event_use")
    for r in rows:
        if r["phase"] == "U5":
            r.update(status="done", rust_path=SRC.format("console") + "; " + GLUE + "mod.rs", test=T.format("console"), notes="the `console` and `game` events feed the buffer and keep the store's games current")
            n["done"] += 1
    save("event_use", rows)

    rows = load("shortcut")
    for r in rows:
        if r["phase"] == "U5":
            r.update(status="done", rust_path=GLUE + "dialogs.rs", test=PAGES, notes="Enter in a dialog's text field presses its primary button (ignore reason, server, rename)")
            n["done"] += 1
    save("shortcut", rows)
    print(n)


main()
