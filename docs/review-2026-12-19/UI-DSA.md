# Discover / Skin / Accounts review (UI-DSA)
Summary: (in progress)

## Findings (raw, being written incrementally; sorted at the end)

### [BROKEN] Offline: Discover instance picker is empty though six local instances exist (UI-DSA-01)
- Where: crates/vx-ui-discover/src/bridge.rs:28-41 (spawn_bootstrap), controller.rs:352-366 (load)
- What happens / repro: start app with network blocked, open Discover, open "Install to". Menu shows "No instances available / Create instance". Results show "Couldn't reach Modrinth".
  `spawn_bootstrap` joins `list_instances` and `list_versions` with `and_then`, so when only the Mojang version manifest fails (piston-meta offline) the instance list is thrown away too and `mark_unreachable()` is shown with the Modrinth name. Log: `list_versions failed: Could not reach piston-meta.mojang.com`.
- Expected: local instances always listed; versions fall back to the built-in list; the error names the real failure.
- Suggested fix: in spawn_bootstrap, treat the two results separately: `instances` Ok → apply_instances; `versions` Err → keep the default DiscoverState.versions (or instance versions). Only search-failures should set the Error state.
- Evidence: shots-UI-DSA/d11.png, /tmp/vx-43.log
  Verified: dropping a cached `version_manifest_v2.json` into the test home made the picker list all five normal instances (shots d26.png).

### [BROKEN] Leaving Horizon mode: filters show Mods/Fabric/Modrinth but the search still goes to the Horizon registry (UI-DSA-02)
- Where: crates/vx-ui-slint/ui/pages/discover.slint:134-139 (select-option cascade), crates/vx-ui-discover/src/controller.rs:105-123 (on_filter_changed), filters.rs set_instance
- What happens / repro: Discover, Loader -> Horizon (Install to becomes Northstar). Then Content -> Mods. The page shows Content Mods, Loader Fabric, Source Modrinth, Install to Northstar, but the result panel says "Couldn't reach Horizon" (the search went to horizon_registry_search). Offline variant without a Horizon instance: after Content -> Mods the page keeps "No Horizon instance available".
  Cause: the Slint cascade changes 2-3 labels (loader, source, content, instance-name) but sends only one `filter-changed(menu, option)`, so the view model keeps loader="horizon"/source. Then the controller's loader/content branch re-selects the instance whose label is still in "Install to" (Northstar) and `Filters::set_instance` forces horizon mode again. `push()` never writes content/loader/source back to the page, so UI and VM drift apart.
- Expected: leaving Horizon really searches Modrinth/Fabric and clears/repicks a normal target instance.
- Suggested fix: make Rust the single owner: send one `filters-changed` with all labels (or have the controller do the cascade) and have `push()` write content/loader/source/instance-name back. When leaving Horizon, reset instance-name/id to the first normal instance (or empty).
- Evidence: shots-UI-DSA/d28.png (Horizon), d29.png (after Content->Mods: Fabric/Modrinth shown, "Couldn't reach Horizon"), d23.png (offline variant)

### [BROKEN] Picking a target instance syncs Minecraft but not Loader (UI-DSA-03)
- Where: crates/vx-ui-discover/src/filters.rs:239-254 (`Filters::set_instance`), controller.rs on_instance_selected
- What happens / repro: Install to -> Sky Factory (Forge 1.20.1). Minecraft becomes 1.20.1 but Loader stays Fabric, and the line reads "Compatible with Sky Factory". Search/installs use loader=fabric for a Forge instance (list_content_versions with fabric, plan likely blocked -> "This project cannot be installed for the selected instance"). Same for Winterhold (Quilt), Create Workshop (NeoForge), Cherry Grove (vanilla).
- Expected: choosing an instance sets the Loader filter (and label) to the instance loader; vanilla instance -> only content kinds that make sense (resource packs/shaders/data packs/worlds) or a hint.
- Suggested fix: in set_instance always set `self.loader = instance.loader.to_ascii_lowercase()` for non-Horizon; push the loader label back to DiscoverState.loader-value in push().
- Evidence: shots-UI-DSA/d27.png

### [NEEDS FIXING] Stale "No Horizon instance" text stays as the Install-to value and in "Compatible with No Horizon instance" (UI-DSA-04)
- Where: discover.slint:134-135 sets `root.instance-name = "No Horizon instance"`; filter_panel.slint:127 builds "Compatible with " + instance-name; controller.rs apply_bootstrap only sets a default when instance-name is empty.
- Repro: with no Horizon instance, Loader -> Horizon: right line reads "Compatible with No Horizon instance". Switch back to Fabric: Install to still says "No Horizon instance" in white (not placeholder) and a later bootstrap never replaces it (d24.png, d25.png).
- Expected: empty instance-name (placeholder "Choose instance"/disabled) and no "Compatible with" line.
- Suggested fix: set instance-name "" when there is no Horizon instance (the control is already disabled via instance-disabled); on leaving Horizon reset to first normal instance.
- Evidence: shots-UI-DSA/d20.png, d24.png

### [BROKEN] Category filter: names are turned into slugs by lowercasing, so most CurseForge (and any cross-source) categories fail and show as "Couldn't reach <source>" (UI-DSA-05)
- Where: crates/vx-ui-discover/src/filters.rs:157-168 (`category_from_label`), controller.rs:103; backend crates/vx-content/src/content/facade.rs:240-258 (`category_ids`) emits `{"code":"skipped"}` errors; model.rs:170-177 counts every error as a failed source; view_model.rs accept() -> Error.
- What happens: the category menu lists merged names from both sources (facade.categories). The UI maps "API and Library" -> "api-and-library", "Armor, Tools, and Weapons" -> "armor,-tools,-and-weapons", while CurseForge slugs are e.g. "library-api", "armor-weapons-tools". Also a Modrinth-only category chosen with Source CurseForge. The backend skips the source with code "skipped", the UI sees 0 hits + failed source and shows "Couldn't reach CurseForge. Check your connection" - wrong message, and the filter never works. The correct helper `category_slug(categories_json, label)` exists in filters.rs but is unused (only tests call it).
- Expected: label -> real slug from the category list; categories list scoped to the chosen source; a "skipped" error shown as "CurseForge has no category X" (or filtered out), not as a network failure.
- Suggested fix: keep the raw `[{slug,name,sources}]` from list_content_categories in Ctl, map with category_slug, filter menu entries by `sources` containing the current source; in parse_search ignore errors with code "skipped" for failed_sources (or show its message).
- Evidence: code (offline can't hit the API); categories JSON shape at facade.rs:270-276.

### [BROKEN] Every Pressable-based button needs two clicks: the first click only gives keyboard focus (UI-DSA-06, cross-cutting)
- Where: crates/vx-ui-slint/ui/widgets/motion.slint:75-97 (`Pressable`: `ta := TouchArea` then `fs := FocusScope` declared after it, so the FocusScope is on top). Slint 1.19.1 `FocusScope::input_event` (i-slint-core items/input_items.rs:645-655) returns `EventAccepted` for a press when `focus-on-click` (default true) and it has no focus yet, so the TouchArea below never sees that press.
- Affects: SkinButton (Apply/Reset/Choose PNG/Classic/Slim/Retry/card Apply), controls/buttons.slint Button (Discover "Load more"), play_button, accounts ProfileButton, account_menu rows, panels/*, settings nav, mod tiles, server cards... anything built on Pressable.
- Repro (Skin page, offline): Catalog shows "Couldn't reach laby.net" + Retry. Move pointer away, click Retry once -> no new `skin_catalog failed` line in /tmp/vx-43.log (count stays 2); click again -> count 3; after the rebuild, the new Retry again needs two clicks (count stays 3). Same with Slim (first click only shows hover/focus), cape Apply (first click nothing, second click calls set_offline_cape).
- Expected: one click = one action.
- Suggested fix: in Pressable set `focus-on-click: false` on `fs` (and call `fs.focus()` from the TouchArea `clicked` if click-to-focus is wanted), or declare the FocusScope before the TouchArea so the TouchArea is on top. DiscoverButton/DiscoverFilterControl already use `focus-on-click: false` and work on first click.
- Evidence: shots-UI-DSA/s11.png (Slim: hover only after first click), s20a.png/s20.png (cape Apply second click), s21.png; log counts above.

### [NEEDS FIXING] SkinButton focus ring sticks forever after any click (UI-DSA-07)
- Where: crates/vx-ui-slint/ui/pages/skin/button.slint:12,21,30 (`focused` set true on click and never reset; border uses `root.focused || press.has-focus`)
- Repro: click Choose PNG, then a cape Apply: both keep a 2px accent border permanently (s14.png Choose PNG, s18.png Apply).
- Expected: ring only while keyboard focused (`press.has-focus`), ideally only for keyboard focus.
- Suggested fix: drop the `focused` property; use `press.has-focus` only.

### [BROKEN] Skin write failures replace the card grid with a "Check your connection" error (UI-DSA-08)
- Where: crates/vx-ui-pages/src/skin.rs `fail()`/`fail_with()` -> `Model::accept_error` (vx-ui-skin/src/page.rs:89-92); browser.slint:84-101 adds the fixed hint "Check your connection and try again." + Retry.
- Repro (offline account "Pablo", no skin file): My Skins shows "No saved skins yet". Click Slim -> backend `set_skin_variant failed: Choose a skin first`; the browser area now reads "Choose a skin first / Check your connection and try again / Retry" and the arm-model toggle stays on Slim although nothing was saved. Same path for card Apply, Save heart, Reset and cape Apply errors (e.g. "Couldn't reach textures.minecraft.net" wipes the cape grid).
- Expected: action errors show inline near the action (like `file-error` under the skin file row) or as a toast; the grid stays; the toggle reverts on failure. For an offline account without a skin, Classic/Slim should just change the local preview (or be disabled with a hint).
- Suggested fix: route action errors to a separate `action-error` property (preview panel line 88 already has a red text slot) and keep `Model.error` for content loads only; on set_skin_variant error restore the previous arm_model; consider making set_variant without a skin a local preview change.
- Evidence: shots-UI-DSA/s12.png (before), s13.png (after Slim), s20.png (cape)

### [BROKEN] Capes: only the first 5 capes can ever be reached (UI-DSA-09)
- Where: crates/vx-ui-slint/ui/pages/skin/browser.slint:120 (Load-more link only `if root.category == "Skins"`); vx-ui-skin/src/page.rs visible_cards() shows 6; backend list has 16+ capes (crates/vx-game/src/accounts/skin_catalog.rs:33+: MINECON 2011..2016, Mojang, Mojang Studios, Migrator, Vanilla, Cherry Blossom, Turtle, Common, Birthday, Copper, Hero, ...).
- Repro: Skin -> category Capes: "No cape" + MINECON 2011..2016 only; no way to page to Mojang/Vanilla/Cherry Blossom etc.
- Expected: all capes reachable (paging link or a scrolling row/grid).
- Suggested fix: show the "More capes ->" link for Capes too (can_load_more already pages the cached list), or make the card row a horizontal BouncyScroll.
- Evidence: shots-UI-DSA/s17.png

### [NEEDS FIXING] Skin "Load more ->" only pages forward; no way back to the previous six (UI-DSA-10)
- Where: vx-ui-skin/src/page.rs:186-200 (`load_more` advances display_offset; nothing decreases it); browser.slint:120-126
- Repro (online): Catalog -> Load more -> the first six are gone; only switching tab/source resets to the start. My Skins with 13 saved skins: "More saved ->" shows 7-12, then 13, then the link disappears with no way back.
- Expected: previous/next arrows (the page already has arrow.slint) or a scrollable row.
- Suggested fix: add a "<- Back" link / left-right arrows driving display_offset +-6.

### [NEEDS FIXING] No equipped/active indicator on skin and cape cards (UI-DSA-11)
- Where: Model computes `Card.active` (page.rs mark_active_cape) but SkinState has no `card-active` and skin-card.slint has no active state.
- Repro: Apply a cape: nothing on the cards says which cape is equipped (the figure also has no cape). Only the heart (favourite) shows a warm border.
- Expected: an "Equipped" badge/accent ring on the active cape/skin.
- Suggested fix: add `card-active: [bool]` to SkinState, set from visible cards' `active`, draw an accent ring + "Equipped" label instead of the Apply button.

### [NEEDS FIXING] Choose PNG does nothing when no desktop portal is available (UI-DSA-12)
- Where: crates/vx-ui-skin/src/upload.rs:35-40 (`rfd` with only the `xdg-portal` feature; Cargo.toml:20); skin.rs finish_pick treats None as "cancelled".
- Repro: Xvfb session (no xdg-desktop-portal FileChooser): click Choose PNG -> no dialog, no message; the button just keeps its focus ring (s14.png). Same on minimal Linux setups without a portal backend.
- Expected: a dialog, or a clear message ("No file chooser available, drop a PNG here").
- Suggested fix: enable rfd's gtk3 fallback or try zenity/kdialog; detect "no portal" vs. cancel (rfd AsyncFileDialog error / check `org.freedesktop.portal.Desktop` on the session bus) and set file_error; add drag-and-drop of a .png onto the preview.

### [NEEDS FIXING] Skin category menu ignores Escape (UI-DSA-13)
- Where: crates/vx-ui-slint/ui/pages/skin/browser.slint:130-160 (no FocusScope/key handler); Discover's menus do handle Escape (discover.slint:107-108).
- Repro: open Skins/Capes menu, press Escape -> stays open (s15.png/s16.png). Outside click does close it.
- Suggested fix: same pattern as Discover: a FocusScope that takes focus on open and closes on Key.Escape.

### [BROKEN] "Remove profile" confirm dialog has no buttons: a profile can't be removed (UI-DSA-14, cross-cutting ConfirmDialog)
- Where: crates/vx-ui-slint/ui/controls/confirm-dialog.slint:20-26. The message Text and the Cancel/Confirm Buttons are `@children` of DialogFrame but use `parent.width`/`parent.height`, which is the DialogFrame (the full 1920x1080 overlay), not the 560x380 card they are drawn in (surfaces.slint:23-57). Buttons land at x=1920-252, y=1080-62 inside the card and are clipped away.
- Repro: Accounts -> any "Remove profile" -> dialog "Remove this profile? / This removes the account from the launcher." with an empty body and no Cancel / Remove profile buttons. Only x and Escape close it. accounts.json unchanged.
- Expected: Cancel + "Remove profile" buttons at the card's bottom-right.
- Suggested fix: in confirm-dialog.slint position against the card size, e.g. expose `card-width/card-height` from DialogFrame (min(560px, w-40), min(380px, h-40)) and use them, or put the buttons in a layout inside DialogFrame. Same component is used by app.slint:261 (instance-more confirms) and host/instance.slint:277 (modpack confirm), so those are probably also button-less.
- Evidence: shots-UI-DSA/a15.png

### [BROKEN] Microsoft sign-in never shows the device code or opens the browser (UI-DSA-15)
- Where: crates/vx-ui-accounts/src/page.rs:167-172 (`mutate(start_microsoft_login)` ignores the reply and just reloads). Backend crates/vx-game/src/accounts/sessions.rs:145-168 returns `{task_id, user_code, verification_uri, expires_in}` and starts a background task that polls for up to 15 minutes; `open_microsoft_login` (bridge.rs:88-95) exists but nothing in the UI calls it; no UI reads `user_code` (grep).
- Repro (code; offline the call fails at device_code with "Could not reach Microsoft"): click Sign in with Microsoft online -> no code, no browser; the task waits in the background and times out.
- Expected: a dialog with the code (copy button), "Open sign-in page" (open_microsoft_login), progress from the `login` bus events, cancel.
- Suggested fix: on Ok show a SignIn dialog in accounts.slint bound to new AccountsState props (user-code, verification-uri, login-state); subscribe to the `login` bus event; reload on success. (Design of the dialog may need the owner's eye, but the flow is unusable today.)

### [BROKEN] Accounts page goes stale when the active account is switched from the header menu (UI-DSA-16)
- Where: crates/vx-ui-accounts/src/page.rs:213-219 (the `accounts` bus subscription only calls header::refresh; the page reloads only on route visits).
- Repro: on Accounts, open the header chip menu, pick Pablo (two clicks, see UI-DSA-06). accounts.json active=pablo, header says Pablo, but the page still shows Steve_2 as "Active for launch" and Pablo under Other players; the old error line also stays.
- Expected: page follows every `accounts` publish.
- Suggested fix: in that subscription also call `reload(&ui, &b)` when `Nav.route == "accounts"`.
- Evidence: shots-UI-DSA/a28.png, a29.png

### [BROKEN] "Change skin" on another player's row edits the ACTIVE account (UI-DSA-17)
- Where: crates/vx-ui-slint/ui/pages/accounts/account_line.slint:73 (row button), crates/vx-ui-accounts/src/page.rs:174-180 (ignores id, comment says only the active account has the button).
- Repro: 20-player state, click Change skin on "Kian": Skin page opens for the active account (Pablo); applying there changes Pablo's skin.
- Expected: either no Change skin on non-active rows, or make that account active first (with feedback) and then open Skin.
- Suggested fix: remove the row button (matches the page.rs comment) or call set_active_account then Nav.go("skin").
- Evidence: shots-UI-DSA/tour/24-accounts-20-players.png, code

### [NEEDS FIXING] "Sign out" offered on Offline and Ely.by rows, backend refuses (UI-DSA-18)
- Where: account_line.slint:74; backend `sign_out_account` -> "Only Microsoft accounts sign out".
- Repro: Other players -> Pablo (Offline) -> Sign out -> red "Only Microsoft accounts sign out".
- Suggested fix: show Sign out only for provider == "Microsoft" (and reflow the row so there is no hole).
- Evidence: shots-UI-DSA/a17.png

### [NEEDS FIXING] Accounts error line overlaps the first player row and never clears on its own (UI-DSA-19)
- Where: crates/vx-ui-slint/ui/pages/accounts.slint:162 (`Text { y: 90px }` drawn over the list which starts at y 79).
- Repro: any failed action (duplicate offline name "Steve_2 already exists", Microsoft offline, sign out offline): red text sits on top of the first row's name/avatar (a17, a24, a25). It stays until a later successful reload.
- Suggested fix: reserve a line above the list (push list down while message != "") or show a toast; clear on next action / after a few seconds.

### [NEEDS FIXING] Offline profile field: Enter does nothing and the name stays after adding (UI-DSA-20)
- Where: accounts.slint:149-152 (TextInput without `accepted`), page.rs add_offline (never clears offline-name; AccountsHost doesn't bind it).
- Repro: type "Steve_2", Enter -> nothing (a11). Click "Use offline profile" -> added, but the field still says Steve_2 (a12); clicking again gives "Steve_2 already exists" (a25). No validation hint for invalid names before submit.
- Suggested fix: `accepted => { root.add-offline(self.text) }`; clear offline-name on success (bind it to AccountsState and clear in mutate's Ok path); trim + validate 3-16 [A-Za-z0-9_] inline.

### [NEEDS FIXING] Ely.by dialog: fields have no boxes, Escape doesn't close, backdrop close keeps password and stale error, Enter doesn't submit (UI-DSA-21)
- Where: accounts.slint:165-190
- Repro: Sign in with Ely.by: label "Username or email" followed by placeholder "Username or email" with no input frame (a18). Escape: stays open (a20). Click backdrop then reopen: username, masked password and old error are still there (a23). Enter in password: nothing.
- Suggested fix: reuse the offline-field box style (#101216 + border) for the three inputs; add FocusScope Escape -> same as Cancel (clear fields); backdrop TouchArea should clear fields like Cancel; `accepted` on password/code -> submit when enabled. Optional: entrance animation like DialogFrame.

### [NEEDS FIXING] Active card says "Offline profiles use the default skin" and hides Change skin, but offline profiles do support custom local skins (UI-DSA-22)
- Where: accounts.slint:96-97, account_line.slint:73; backend LocalSkins (crates/vx-game/src/accounts/skins.rs:326-480) stores uploads/variants/capes for offline accounts and the Skin page enables Choose PNG/Apply for them.
- Expected: Change skin for offline accounts too; remove the wrong sentence.
- Suggested fix: drop the `active-provider != "Offline"` condition and the text.

### [NEEDS FIXING] Header account chip elides any name longer than ~5 characters ("Stev...") (UI-DSA-23)
- Where: crates/vx-ui-slint/ui/chrome/header.slint:414 (`width: 66px` fixed)
- Repro: switch to "Steve_2": chip shows "Stev..." (a14 crop). Minecraft names go up to 16 chars.
- Suggested fix: size the name to its text up to ~130px and shift the chevron, or show the full name in a tooltip. (Header layout is mockup-measured, so the owner may want to choose the max width.)

### [NEEDS FIXING] Active card: big gap between short provider and "/ Active for launch" (UI-DSA-24)
- Where: accounts.slint:93-95 (fixed x 149/248/269)
- Repro: "Offline      /  Active for launch" (a10); fine for "Microsoft".
- Suggested fix: HorizontalLayout with spacing 8px.
