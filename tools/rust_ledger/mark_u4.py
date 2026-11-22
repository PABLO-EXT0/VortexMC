"""U4 ledger update (Home, Accounts, Skins, Onboarding): statuses, rust paths and tests of the rows of phase U4.
Run from the repo root: python3 tools/rust_ledger/mark_u4.py. Idempotent; never touches a row of another phase."""
import glob
import json

E2E = "cargo test -p vx-ui --test u4"
T = {
    "acc": f"cargo test -p vx-ui pages::accounts::tests; {E2E}",
    "login": f"cargo test -p vx-ui pages::login::tests; {E2E}",
    "home": f"cargo test -p vx-ui pages::home::tests; {E2E}",
    "skin": f"cargo test -p vx-ui pages::skin::tests; {E2E}",
    "view": f"cargo test -p vx-ui skin_viewer::tests; {E2E}",
    "wz": f"cargo test -p vx-ui pages::wizard::tests; {E2E}",
}
P = {"acc": "crates/vx-ui/src/pages/accounts.rs", "login": "crates/vx-ui/src/pages/login.rs", "home": "crates/vx-ui/src/pages/home.rs",
     "skin": "crates/vx-ui/src/pages/skin.rs", "view": "crates/vx-ui/src/skin_viewer.rs", "wz": "crates/vx-ui/src/pages/wizard.rs"}
SLINT = " [window: ui/pages_u4.slint, src/ui_u4.rs]"


def r(status, key, notes="", rust=None):
    return {"status": status, "rust_path": rust or P[key], "test": T[key], "notes": (notes + SLINT).strip()}


def na(notes):
    return {"status": "n/a", "rust_path": None, "test": None, "notes": notes}


def todo(notes, key=None):
    return {"status": "todo", "rust_path": P[key] if key else None, "test": T.get(key), "notes": (notes + SLINT).strip() if key else notes}


COMPONENT = {
    "pages/accounts/rows.js": r("verified", "acc", "badges, sign in again/out gates, remove and sign-out confirmations, the calls"),
    "pages/accounts/microsoft.js": r("verified", "acc", "four states: coming later, not configured, ready (primary/secondary), storage note"),
    "pages/accounts/elyby.js": r("verified", "acc", "panel and storage note"),
    "pages/accounts/dev.js": na("mock mode only (?mock=1): the native app has no mock backend; the states it walks are covered by tests against the scripted backend"),
    "pages/home/actions.js": r("done", "home", "quick_actions() and the three tiles' targets are tested; the Slint Home has no tile row (the layout shows New instance / Discover through the hero and the side cards)"),
    "pages/home/compose.js": dict(todo("MISSING: one Slint arrangement per layout (Prism, XMCL, Crit, Leather) for the pieces compose() already orders; needs the layouts' page chrome decisions of U3 Decisions.md 8", 'home'), status="disputed"),
    "pages/home/horizon.js": r("verified", "home", "all card states, Check for update"),
    "pages/home/info.js": r("verified", "home", "bundled and GitHub notes, show all/less, tip, stat tiles (counting-up animation is not ported)"),
    "pages/home/launch.js": r("done", "home", "menu rows, quick play lists, safe mode, launch arguments; the menu is a list popup without arrow-key navigation (shortcut rows stay todo)"),
    "pages/home/plain.js": r("done", "home", "plain_hero() tested; the Slint hero shows the same text and Launch control with or without the figure (no separate plain card)"),
    "pages/home/quick.js": r("verified", "home", "recent instances and the quick row"),
    "pages/home/quickplay.js": r("verified", "home", "quick_play_ok versions table"),
    "pages/home/scene.js": r("done", "home", "hero: figure, launch split, status panel, quick row, instance pick; no particles/ambient dimming, the saved pick is not persisted between runs"),
    "pages/home/scene_data.js": r("done", "home", "scene look (accent, particles, tint) and the skin the figure starts with"),
    "pages/home/servers.js": r("verified", "home", "ping on open (not within 2 min), add/remove dialogs, join with the quick argument, text-only names and MOTDs, favicon check"),
    "pages/home/side.js": r("verified", "home", "account card, instance rows and chips, row actions, community card"),
    "pages/home/status.js": r("verified", "home", "'Right now' rows from games and tasks"),
    "pages/home/status_panel.js": r("verified", "home", "preparing steps never go backwards, running clock, failure with Repair/Dismiss"),
    "pages/home/update.js": r("verified", "home", "banner from get_integrations, no network call"),
    "components/accountmenu.js": dict(todo('MISSING: a slot in the layout top bars (U3 `Bar` in layouts.slint) to host the chip; the menu rows and chip label are done and tested', 'acc'), status="disputed"),
    "components/accounttype.js": r("verified", "login", "names of the three account kinds"),
    "components/avatar.js": r("done", "skin", "face from the skin or the painted default, lettered tile while loading; status dots are not drawn"),
    "components/elyby_login.js": r("verified", "login", "form, two-factor, error copy, password cleared after every answer and on close, never in Debug output"),
    "components/login.js": r("verified", "login", "device-code dialog against the scripted backend: code, signing, done, failure, retry, cancel-on-close; copy button shows the hint toast (no clipboard crate)"),
    "components/login_views.js": r("verified", "login", "all 15 failure kinds with their copy, retry gate, code timer"),
    "components/skinhead.js": r("verified", "skin", "head_pixels: face under hat, per-url cache bounded to 64"),
    "components/skinlib.js": r("done", "skin", "skins (mine/catalog, LabyMod/Critical, order, search, show more, save/delete/apply) and capes (own or catalog); the order select and the New skin card (needs a file dialog) are not in the window"),
    "components/skinviewer.js": na("the CSS-3D box model is the webview's fallback; the native model is the CPU rasteriser (ADR 0001), still frame under reduced motion"),
    "components/wizard/done.js": r("verified", "wz", "summary rows, Open Home / Open <instance>"),
    "components/wizard/folder.js": r("done", "wz", "path, choose, open, default, restart-now footer; the shared data-folder panel of Settings is U7's"),
    "components/wizard/importstep.js": r("done", "wz", "found/nothing/failed states; Import opens the instances import (U6's wizard)"),
    "components/wizard/index.js": r("verified", "wz", "resume, save after every move, back, skip (also Esc), finish, dots"),
    "components/wizard/instance.js": r("verified", "wz", "version pick, four kinds, created/failed/done states"),
    "components/wizard/look.js": r("done", "wz", "six base themes and eight accents commit the same patch as Settings; the free colour picker is U7's"),
    "components/wizard/profile.js": r("verified", "wz", "name rule, existing profile, error copy"),
    "components/wizard/welcome.js": r("verified", "wz", "points and Get started"),
    "hero/accent.js": r("verified", "home", "accent_from_pixels is U3's autotint.rs (tested against the JS)", "crates/vx-ui/src/autotint.rs"),
    "hero/activity.js": dict(todo('MISSING: window hidden/unfocused events fed from shell.rs to ui_u4 (the figure stops when its page closes; Activity is tested)', 'home'), status="disputed"),
    "hero/gestures.js": r("verified", "view", "wave, held pose, click/double-click timing; Enter waves, arrows turn"),
    "hero/look.js": r("verified", "view", "look target, springs, settle"),
    "hero/model_pool.js": na("no GL contexts to pool: the figure is a plain struct whose buffers are freed when its page closes"),
    "hero/outside_cursor.js": dict(todo("MISSING: a timer polling the backend cursor position while settings.track_outside is on, and mapping it to the figure's look target"), status="disputed"),
    "hero/picture_io.js": r("verified", "skin", "PNG magic, size, 256 KB, 64x64/64x32"),
    "hero/prefs.js": r("verified", "home", "Lite and reduced motion in one place"),
    "hero/scene.js": r("verified", "home", "tint, particle kind, scene key, accent (autotint.rs)"),
    "hero/skin_default.js": r("done", "skin", "painted default skin: deterministic per name, accent on collar and cuffs; not compared pixel by pixel with the JS output"),
    "hero/skin_flat.js": r("verified", "skin", "front figure 16x32 incl. second layer and legacy mirror"),
    "hero/skin_model.js": r("done", "view", "pose, walk, look, drag inertia, wave, held pose, adaptive resolution tiers; frame rate and tiers are timing-based and untested on real hardware"),
    "hero/skin_preview.js": r("done", "view", "figure on the skin page: drag, keys, drop is not wired (no file-drop hook yet)"),
    "hero/soft_raster.js": r("done", "view", "same maths as the JS rasteriser; no JS pixel vectors"),
    "hero/sound.js": r("done", "home", "ready, error and launch cues go through the Sfx global of the sound engine (it applies ui.sound, volume and Lite); the cue calls are asserted in the e2e test, not the audio"),
    "hero/stage.js": dict(todo("MISSING: honouring settings skin_source/skin_file/flat_file/cape_file/track_outside when choosing the Home figure's skin", 'home'), status="disputed"),
}
PAGE = {
    "page/accounts": r("verified", "acc", "plate, others, Microsoft/Ely.by/offline cards, dialogs"),
    "page/home": r("done", "home", "see U4-NOTES.md: Vortex arrangement only, no particles"),
    "page/skin": r("done", "skin", "figure, arms, choose/discard/reset/apply, managed card, library; file picking uses VORTEXMC_SKIN_FILE until the file dialog lands"),
    "route/accounts": r("verified", "acc", "route opens and frees its page"),
    "route/home": r("done", "home", "route opens and frees its page"),
    "route/skin": r("verified", "skin", "route with ?id= (or the active profile), frees the model on leave"),
}
DIALOG = {
    "dialog/elyby_login/L65": r("verified", "login", "the Ely.by sign-in dialog"),
    "dialog/login/L33": r("verified", "login", "the Microsoft sign-in dialog"),
    "dialog/rows/L27": r("verified", "acc", "remove confirmation"),
    "dialog/rows/L31": r("verified", "acc", "sign-out confirmation"),
    "dialog/servers/home_servers.add_a_server_to_home": r("verified", "home", "add server"),
    "dialog/servers/L52": r("verified", "home", "remove server confirmation"),
    "dialog/skin/skin.use_the_default_skin": r("verified", "skin", "reset confirmation"),
}
SHORTCUT = {
    "shortcut/key/elyby_login/rate_limited": r("verified", "login", "error kind table (not a key)"),
    "shortcut/key/elyby_login/network": r("verified", "login", "error kind table (not a key)"),
    "shortcut/key/elyby_login/keychain": r("verified", "login", "error kind table (not a key)"),
    "shortcut/key/login/rate_limited": r("verified", "login", "error kind table (not a key)"),
    "shortcut/key/login/network": r("verified", "login", "error kind table (not a key)"),
    "shortcut/key/login/not_configured": r("verified", "login", "error kind table (not a key)"),
    "shortcut/key/login/keychain": r("verified", "login", "error kind table (not a key)"),
    "shortcut/key/stage/Enter": r("verified", "view", "Enter on the figure waves (e2e: figure_key)"),
    "shortcut/key/launch/ArrowDown": r("verified", "home", "ArrowDown/ArrowUp move over the choosable rows (headings and disabled rows skipped, wrapping), Enter chooses, Esc closes; e2e: launch_menu_key"),
    "shortcut/key/launch/ArrowUp": r("verified", "home", "ArrowDown/ArrowUp move over the choosable rows (headings and disabled rows skipped, wrapping), Enter chooses, Esc closes; e2e: launch_menu_key"),
    "shortcut/key/servers/Enter": r("done", "home", "Enter in the add-server fields saves (Field committed)"),
}
EVENT = {"event_use/login@login": r("verified", "login", "login events drive the dialog; events of another task are ignored")}
BRIDGE_NA = {
    "bridge_call/components/skinlib:delete_saved_skin": r("done", "skin", "call name and arguments tested as a Call (library_mine_filters_locally...); not driven through the window"),
    "bridge_call/components/skinlib:save_skin": r("done", "skin", "call name and arguments tested as a Call (Save and New skin); not driven through the window"),
    "bridge_call/components/wizard/instance:create_fast_instance": r("done", "wz", "call name and arguments tested (create_call); the e2e test creates a Modded instance, not a Fast one"),
    "bridge_call/hero/outside_cursor:get_cursor_position": dict(todo('see hero/outside_cursor.js'), status="disputed"),
    "bridge_call/hero/outside_cursor:get_cursor_support": dict(todo('see hero/outside_cursor.js'), status="disputed"),
    "bridge_call/hero/stage:report_ui_error": na("the CPU figure has no GPU failure path to report; a skin that cannot be decoded falls back to the painted default"),
    "bridge_call/pages/accounts/dev:app_info": na("dev.js is mock-mode only"),
}

changed = 0
for f in sorted(glob.glob("docs/native-ui/ledger/*.json")):
    rows = json.load(open(f, encoding="utf-8"))
    for row in rows:
        if row.get("phase") != "U4":
            continue
        rid = row["id"]
        upd = None
        if rid.startswith("component/"):
            upd = COMPONENT.get(rid[len("component/"):].removeprefix("components/") if False else rid[len("component/"):].replace("components/", "components/", 1))
            if upd is None:
                upd = COMPONENT.get(rid[len("component/"):])
        elif rid in PAGE:
            upd = PAGE[rid]
        elif rid in DIALOG:
            upd = DIALOG[rid]
        elif rid in SHORTCUT:
            upd = SHORTCUT[rid]
        elif rid in EVENT:
            upd = EVENT[rid]
        elif rid in BRIDGE_NA:
            upd = BRIDGE_NA[rid]
        elif rid.startswith("bridge_call/"):
            src = open("crates/vx-ui/tests/u4.rs", encoding="utf-8").read()
            method = rid.split(":")[-1]
            if f'"{method}"' in src:
                upd = {"status": "verified", "rust_path": "crates/vx-ui/src/ui_u4.rs", "test": E2E, "notes": "name, argument order and envelope as the JS; the scripted backend of tests/u4.rs answers and the test asserts the call"}
        if upd is None:
            print("unmatched", rid)
            continue
        row.update(upd)
        changed += 1
    json.dump(rows, open(f, "w", encoding="utf-8"), indent=1, ensure_ascii=False)
    open(f, "a", encoding="utf-8").write("\n")
print("rows updated:", changed)
