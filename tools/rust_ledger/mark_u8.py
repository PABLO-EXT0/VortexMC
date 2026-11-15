"""U8 ledger rows (Horizon): status, rust_path, test and notes. Run from the repo root: python tools/rust_ledger/mark_u8.py.
Rows with a missing piece become `disputed` with the piece named (U5/U7 convention); none is deleted or weakened."""
import json
import re
from pathlib import Path

L = Path(__file__).resolve().parents[2] / "docs" / "native-ui" / "ledger"
HZ = "crates/vx-ui/src/pages/hz/{}.rs"
T = "cargo test -p vx-ui pages::hz::{}"
PAGE = "cargo test -p vx-ui --test u8"
HOST = "crates/vx-ui/src/u6host/u8host.rs"

# JS file (without .js) -> hz module
MOD = {
    "pages/horizon": "runtime", "pages/horizon/server": "server", "pages/horizon/gate": "gate", "pages/horizon_project": "project",
    "pages/instance/horizon": "channel", "pages/instance/horizon_config": "config", "pages/instance/horizon_convert": "channel",
    "pages/instance/horizon_mods": "mods", "pages/instance/horizon_pack": "pack", "pages/instance/horizon_prepare": "prepare",
    "pages/instance/horizon_row": "mods", "pages/instance/horizon_sets": "sets", "pages/instance/horizon_trust": "trust",
    "pages/instance/horizon_updates": "updates", "components/channel": "channel", "components/horizon": "runtime",
    "pages/discover/horizon": "discover",
}
DISPUTED = {
    "component/pages/horizon/gate.js": "the five gate cases, their words and the one action each are done and tested; the action opens the Accounts page (#/accounts) instead of the sign-in dialog itself, because that dialog (U4's login flow) is not reachable from the U6 page host",
    "component/pages/instance/horizon_mods.js": "the tab (sections, rows, on/off, details, delete with Undo, Add file, Add folder, export, java banner, nightly note) and the dropped-file flow (add_dropped: refused files never reach the backend) are done and tested; dropping files onto the card needs OS file-drop events in the native window (ADR 'not tried'); Add file does the same",
    "component/pages/instance/horizon_prepare.js": "state, profile, estimate, every build button with its exact options, the trust gate, progress, cancel, log, base check, keep-this-group and the prerequisites banner are done and tested; 'Copy command' shows the command in a message (the native window has no clipboard call)",
}
NOTES = {
    "dialog/horizon_trust/horizon_native.trust_title": "the trust dialog: same blocks in the same order, the tick is required and never on by default (the confirm button sleeps until it is ticked), the data sent is horizon_native_confirm(review_id, fingerprint, true); a refusal by the backend is a toast (the JS wrote it on the button)",
}


def load(kind):
    return json.loads((L / f"{kind}.json").read_text(encoding="utf-8"))


def save(kind, rows):
    (L / f"{kind}.json").write_text(json.dumps(rows, indent=1, ensure_ascii=False) + "\n", encoding="utf-8")


def done(r, path, test, notes=None):
    r.update(status="done", rust_path=path, test=test)
    if notes is not None:
        r["notes"] = notes


def js_of(rid):
    m = re.match(r"(?:component|bridge_call)/(.+?)(?:\.js)?(?::.*)?$", rid)
    return m.group(1) if m else None


def main():
    n = 0
    rows = load("component")
    for r in rows:
        js = js_of(r["id"])
        if r["phase"] == "U8" or js == "pages/discover/horizon":
            if r["id"] == "component/components/risk.js":
                done(r, "crates/vx-ui/src/u5/settings.rs", "cargo test -p vx-ui u5::settings", "the risk dialog of the settings save, shared with Horizon's pages (U5)")
            elif js in MOD:
                m = MOD[js]
                done(r, HZ.format(m), T.format(m), DISPUTED.get(r["id"]) and None)
                if r["id"] in DISPUTED:
                    r.update(status="disputed", notes=DISPUTED[r["id"]])
                r["notes"] = r.get("notes") or "headless flow over the Api/Tasks/Ui seams with the exact bridge names and wording; drawn by u6host/u8host.rs through the U6 views"
            n += 1
    save("component", rows)
    for kind in ("bridge_call",):
        rows = load(kind)
        for r in rows:
            js = js_of(r["id"])
            if (r["phase"] == "U8" or js == "pages/discover/horizon") and js in MOD:
                m = MOD[js]
                done(r, HZ.format(m), T.format(m), "name, argument order and answer shape as the JS calls it; tested against scripted answers shaped like mock_horizon.js")
                n += 1
        save(kind, rows)
    rows = load("dialog")
    dm = {"risk": None, "horizon_config": "config", "horizon_convert": "channel", "horizon_pack": "pack", "horizon_prepare": "prepare", "horizon_row": "mods", "horizon_sets": "sets", "horizon_trust": "trust", "horizon_updates": "updates"}
    for r in rows:
        if r["phase"] != "U8":
            continue
        k = r["id"].split("/")[1]
        if k == "risk":
            done(r, "crates/vx-ui/src/u5/settings.rs", "cargo test -p vx-ui u5::settings")
        else:
            done(r, HZ.format(dm[k]), T.format(dm[k]) + " ; " + PAGE, NOTES.get(r["id"]))
        n += 1
    save("dialog", rows)
    rows = load("shortcut")
    for r in rows:
        if r["id"] == "shortcut/key/horizon_sets/Enter":
            done(r, HZ.format("sets"), T.format("sets"), "Enter in the set-name box saves (the dialog's input commits); an empty name keeps the dialog open, as the JS did")
            n += 1
    save("shortcut", rows)
    for kind in ("page", "route"):
        rows = load(kind)
        for r in rows:
            if r["phase"] == "U8":
                m = "project" if "project" in r["id"] else "runtime"
                done(r, HZ.format(m), T.format(m) + " ; " + PAGE, "Horizon page on the U6 host (u6host/u8host.rs); with ?instance=ID it is the Horizon instance's channel card and Mods tab, which the instance page's Mods tab opens")
                n += 1
        save(kind, rows)
    print("rows set:", n)


main()
