# Horizon / Servers / Settings review (UI-HSS)
Summary: CRUCIAL 2, BROKEN 12, NEEDS FIXING 11, GOOD 18 groups (listed at the end).
Scope: Horizon page (first pass), Servers page (empty, create, running, detail, console, join, start/stop/delete), every Settings tab (Appearance Theme/Wallpapers/Presets, Interface, Tab order, Home & startup, Motion & sound, Launcher, Java, Downloads, Storage, Usage, Security & privacy, Audit log, Updates, About) and persistence after an app-only restart. Live app on Xvfb :44 against the seeded home /tmp/vxh-44, plus code tracing. Already-known items (BE-SHELL-06/07/08, BE-HZN-01/04/05) are referenced, not repeated.

## Findings

### [CRUCIAL] The settings confirm overlay does not block clicks: a click behind it re-targets Continue (cleared caches by accident) (UI-HSS-14)
- Where: crates/vx-ui-slint/ui/pages/settings_more/content.slint:25-43 (overlay `Rectangle { background: #00000078 }` has no TouchArea, no Escape key handling).
- Repro (live): Security > View checks (overlay opens) -> click the dimmed "Clear caches" button behind it -> the same dialog stays, but `confirm-action` is now `confirm:clear_caches` -> Continue -> caches cleared (audit log shows "Clear caches - Just now"). The same works with "Forget sign-ins" behind the overlay, which signs every account out.
- Expected: the overlay is modal (eats clicks, Escape/outside click = Cancel), and the dialog says which action it confirms ("Clear caches?", "Forget all sign-ins?").
- Fix: add a full-size `TouchArea { clicked => { root.confirm-action = ""; } }` as the overlay's first child and a FocusScope for Escape; show a per-action title/body (map confirm:clear_caches / clear_stored_tokens / clear_audit_log to text).
- Why CRUCIAL: the fix is small, but today a stray click can wipe all saved sign-ins or the audit log with no undo (data-loss risk). The owner should also decide whether these actions need a typed or second confirmation.
- Evidence: shots-UI-HSS/z41.png (overlay), z43.png (audit log entry "Clear caches" after clicking behind the overlay).

### [CRUCIAL] "Motion & sound" has no sound settings, and the app has no sound at all (UI-HSS-18)
- Where: crates/vx-ui-slint/ui/pages/settings/motion.slint (only Motion style, Reduce motion, Reduce transparency, Lite mode); crates/vx-ui-settings/src/lib.rs NAVIGATION "Motion & sound" with a speaker icon; schema keys `appearance.sound_enabled` / `sound_volume` exist (vx-core/src/config/mod.rs:96-97) and controller.rs pushes them to SettingsState, but no control and no audio code exist (no rodio/cpal/sound player anywhere in crates/).
- What happens: users open "Motion & sound" and find nothing about sound.
- Expected / decision for the owner: either rename the section to "Motion" (and the icon), or build UI sounds (click/hover/launch) with the Sound + Volume rows wired to the existing keys. That is a product decision.
- Suggested fix (rename path): settings/lib.rs NAVIGATION + settings.slint label/icon + header_tabs not affected; drop the unused SettingsState sound properties. (Build path: add a small audio crate and two SettingRows.)
- Evidence: shots-UI-HSS/z28.png.

### [BROKEN] Every Horizon build change fails with "Pick a world from the list" when the instance has worlds (UI-HSS-01)
- Where: crates/vx-horizon/src/bridge.rs:189-193 (world_backup closure) -> vx-content/src/backups.rs:291 -> vx-content/src/worlds.rs:159-161
- Repro (live): seeded home + two fake builds in /tmp/vxh-44/horizon/builds (b100, b101). Horizon page -> hover "Horizon 0.9.1" -> Remove -> Yes. Setup card shows red "Pick a world from the list" + Retry; build is not removed. Log: `horizon_remove_build failed: Pick a world from the list`.
- Cause: the closure passes the whole world object from `worlds.list()` (`{"folder":..,"title":..}`) to `create_world`, which calls `worlds.path(id, world)` expecting a folder-name string.
- Impact: before_build_change runs before remove-build, channel update, move-base etc. -> any Horizon instance with a world can never change build.
- Fix: `backups.create_world(instance_id, &world["folder"], ...)`; add a test with a real world.

### [BROKEN] Setup step 3 "Prepare game" always fails: "build_id must be a non-empty string" (UI-HSS-02)
- Where: crates/vx-ui-horizon/src/page.rs:247 `cc.prepare(None, done)` -> controller.rs:102 sends `Value::Null` -> vx-horizon/src/bridge.rs:392-395 `opt_str` -> vx-core/src/bridge.rs:99 `require_str` rejects anything that isn't a JSON string (allow_empty only allows "").
- Repro (live): fake builds installed, Horizon -> Setup -> click "3 Prepare game". Red "build_id must be a non-empty string" + Retry. Log: `horizon_prepare failed: build_id must be a non-empty string`.
- Expected: prepares the newest build (empty id = newest per check_build_id).
- Fix: in controller.rs send `Value::String(build_id.unwrap_or_default())`, or make `opt_str` treat Null as "". Also the raw validation text is developer wording.

### [BROKEN] Every Pressable-based button/card eats the first click when it is not focused (root cause found) (UI-HSS-03)
- Where: crates/vx-ui-slint/ui/widgets/motion.slint:75-97 (`Pressable`): the `fs := FocusScope` is declared AFTER `ta := TouchArea`, so it sits on top and gets the press first. In Slint 1.19.1 (`i-slint-core/items/input_items.rs:645-655`) a FocusScope with the default `focus-on-click: true` that does not have focus takes focus on press and returns `EventAccepted`, so the TouchArea never sees the click. Second click (now focused) works.
- Affects: every `Button` (controls/buttons.slint:26), server cards (servers/card.slint `tile`), welcome quick-start tiles, New server / Create / Cancel / Save settings / Start / Delete etc. app-wide (50 .slint files use Button/Pressable).
- Repro (live): My servers -> click "New server" once -> nothing; click again -> dialog. Loop {New server, Cancel}: about every other click is dropped (when focus moved to the other button). Server card: 1-3 clicks to open. Settings tab "Save settings": first click nothing, second saves (server.json changed only after the 2nd click). Toggles and nav tabs (no such FocusScope) work on every click.
- Expected: one click = one action.
- Fix: in Pressable set `focus-on-click: false` on `fs` (and call `fs.focus()` from `ta.clicked` if keyboard focus after click is wanted), or declare `fs` before `ta`. builds.slint RowChip already does this correctly. Also audit the other FocusScopes declared after a TouchArea without `focus-on-click: false` (grep list: pages/panels.slint:85, instance/action_button.slint:28, instance/dropdown.slint:30, settings/wallpaper-card.slint:26, settings/wallpapers.slint:23, home/recent_rail.slint:83, skin/tab.slint:14, instance.slint:129, discover.slint:108, discover/filter_panel.slint:47/72/101/126, instance/item_toggle.slint:27, settings/color-picker.slint:74, skin/arrow.slint:10, skin/skin-card.slint:105 — those declared before their TouchArea are harmless).
- Evidence: shots-UI-HSS/s3s.png, s5s.png, s6s.png (click, no dialog), fsm.png (dialog on a later click), d1s.png/d2s.png (card click ignored) -> d3m.png; d5s.png (first Save ignored) -> d6s.png ("Saved.").
- Also seen in this pass: Settings sidebar entries (settings/nav.slint is a Pressable), server detail Start/Stop/Delete/Cancel, wallpaper cards (wallpaper-card.slint:25-26) all need two clicks; see UI-HSS-19 for running server cards.

### [BROKEN] New server dialog: the Server type list is drawn underneath the fields below it (UI-HSS-04)
- Where: crates/vx-ui-slint/ui/pages/servers/create.slint:56-63 (`kind-pick := Dropdown`) with controls/menus.slint (inline list with `z: 5`, which only orders it among the Dropdown's own children).
- Repro: New server -> open "Server type". The options Vanilla/Paper/Purpur show through/under the "Minecraft version" label, version field and error text; Fabric is hidden under Port. Clicking "Paper" hits the version dropdown instead (it opened) and the type stays Vanilla.
- Expected: list above everything.
- Fix: give `kind-pick` (and `version-pick`) `z: 10` in create.slint, or render the menu in a PopupWindow like settings/controls.slint ActionControl does. Check the other 6 `Dropdown {` users.
- Evidence: shots-UI-HSS/c3z.png, c4z.png, c5s.png.

### [BROKEN] Server detail view never shows `ServersState.notice`: start errors and "Copied the address." are invisible (UI-HSS-05)
- Where: crates/vx-ui-slint/ui/pages/servers/detail.slint (no Text bound to `ServersState.notice`; only servers.slint:39 list header shows it). Rust sets the notice in vx-ui-servers-page/src/page.rs:482-487 (copy) and the start/stop error paths.
- Repro (live): fake server "Survival World" (no jar) -> open detail -> Start. Log: `server_start failed: The server jar for Survival World is missing. Create the server again.`; the detail page shows nothing, state stays Stopped. Back on the list, the message appears in the header. Join -> Copy: no feedback.
- Expected: the message shows in the detail header (or a toast).
- Fix: add the notice line under the state label in detail.slint (same style as servers.slint:38-41), or route these through the notifications toast.
- Evidence: shots-UI-HSS/d9s.png vs s10.png (same error visible only on the list).

### [BROKEN] Every Settings dropdown (Theme, Backdrop blur, Title bar, Start on) changes the label but never saves (UI-HSS-06)
- Where: crates/vx-ui-slint/ui/pages/settings/controls.slint:64 (`ActionControl` popup item): `clicked => { root.value = option; popup.close(); root.changed(option); }`
- Repro (live): Settings > Appearance > Theme -> pick "Midnight" (then "Frost"): the box shows the new name, but config.json keeps `"theme":"custom"`, accent/glass/blur unchanged, no error banner, wallpaper/accent do not change. Backdrop blur -> "Low": box shows Low, config keeps `"blur":"medium"`, backdrop not re-blurred. Glass slider and toggles on the same page do save (glass 16 -> 95 written at once), so the bridge path works.
- Cause (most likely): the statement after `popup.close()` never runs: closing the PopupWindow tears down the popup instance that owns the running handler, so `root.changed(option)` (reached through the popup's parent link) is dropped. `root.value = option` ran before the close, hence the misleading label. This is the only PopupWindow in the UI that calls close() before its callback; the other popups (instance_picker.slint:78 `root.create(); root.close();`) emit first.
- Impact: Theme presets, blur, Title bar and Start on are unchangeable from the UI; the label lies until the next refresh/restart.
- Fix: reorder to `root.value = option; root.changed(option); popup.close();` in controls.slint:64. Add a tour/integration check that picking an option calls setting-changed.
- Evidence: shots-UI-HSS/z5.png (Midnight shown), z6.png (Frost shown), z8c.png (Low shown) while config.json stayed theme=custom, blur=medium.

### [BROKEN] Tab order: the up/down arrows never move a tab (UI-HSS-09)
- Where: crates/vx-ui-slint/ui/pages/settings/tab-order.slint:37 `hover := TouchArea { width: 600px; height: root.height; }` declared last in `TabOrderRow`, so it sits on top of `up-area` (x 654) / `down-area` (x 716) at the window's scale and swallows their presses (row hover highlight lights up while the pointer is on the arrows).
- Repro (live): Settings > Interface > Edit tabs -> click Skin "up" (and Home "down", twice each). Nothing moves; config.json `ui.tabs_order` stays `[]`. The visibility toggles on the same rows work (Accounts hidden -> header drops Accounts at once, no overlap).
- Expected: the tab moves one place and the header follows.
- Fix: move `hover := TouchArea` to the top of TabOrderRow (before the arrow Rectangles) so the arrows are above it, or drop it and use `has-hover` from a TouchArea that is declared first. Rust side (`move_tab` -> tab_patch) is fine.
- Evidence: shots-UI-HSS/z23.png (row hover while pointer on the arrow, no move), z25b.png, z25c.png.

### [BROKEN] Settings > Java "Java version" can never be changed: "Unknown setting: home" (UI-HSS-10)
- Where: crates/vx-ui-settings_more/src/lib.rs:210 (`"home.java_major" => ("home", "java_major", ...)` sends `{"home":{"java_major":8}}`) and page.rs:117 (`data.setting("home.java_major")`). In the schema the group lives under ui: crates/vx-core/src/config/mod.rs:55-60 (`ui.home.java_major`), and every consumer (vx-server, vx-horizon/runtime.rs, vx-health) reads `ui.home.java_major`.
- Repro (live): Settings > Java > Java version "21" -> pick "8". Red footer "Unknown setting: home"; log `set_config failed: Unknown setting: home`; config keeps `ui.home.java_major = 21`; the box snaps back to 21. The value shown is always the 21 fallback because the read path is wrong too.
- Expected: saves ui.home.java_major and shows it.
- Fix: in lib.rs send `{"ui":{"home":{"java_major":n}}}` (special-case like trash.keep_days) and read `config["ui"]["home"]["java_major"]` in page.rs; add a test that runs the patch through `vx_core::config` validation.
- Evidence: shots-UI-HSS/z32.png, /tmp/vx-44.log.

### [BROKEN] Java version menu opens underneath the "Install" row; "17" is hidden and clicking it starts Install (UI-HSS-11)
- Where: crates/vx-ui-slint/ui/pages/settings_more/java.slint:26-30 (the inline menu Rectangle is declared before the `SettingRow { y: 108px ... "Managed runtime" ... }`, so the row draws on top).
- Repro (live): Java > click "21": the list shows 21, then the Install button over the "17" slot, then 8. A click on where 17 should be hits Install (install_java:21).
- Expected: the menu draws above the following rows.
- Fix: move the menu block after the Managed runtime row (or give it `z: 10`), or use a PopupWindow like settings/controls.slint. Same pattern to check in launcher.slint (Discord detail menu) and downloads.slint (resume menu).
- Evidence: shots-UI-HSS/z31.png.

### [BROKEN] Storage section overflows the panel: "Initial setup / Run again" is unreachable and "Open trash" is cut (UI-HSS-12)
- Where: crates/vx-ui-slint/ui/pages/settings_more/storage.slint:22-30 (rows at fixed y up to 770 + 91 px) inside content.slint:28 (`height: parent.height - 130px`, no scroll container).
- Repro (live, 1600x900 window): Settings > Storage. The "Deleted items" row is cut by the panel bottom, "Initial setup - Run again" (restart_onboarding) is completely hidden; the wheel does nothing. Also the label "Keep the last N automatic backups per world" is clipped to "...per wor" with no ellipsis. The page notice line (content.slint:24, y = height-52) would also draw on top of the Open trash row.
- Expected: every row reachable at the default window size; long labels elide or wrap.
- Fix: wrap the section's rows in BouncyScroll (as audit.slint does) or reduce row-height to ~78 px; give SettingRow labels `overflow: elide` and a width that stops before the control; shorten the label to "Automatic backups kept per world".
- Evidence: shots-UI-HSS/z37.png, z38.png (after scrolling: unchanged).

### [BROKEN] Security: "View checks" and "Export ZIP" open a "may remove stored data" confirm and then do nothing (UI-HSS-13)
- Where: crates/vx-ui-slint/ui/pages/settings_more/content.slint:29 (SecuritySection `action-requested(name) => { root.confirm-action = name; }` for EVERY row) + content.slint:41 (Continue only handles the three `confirm:` names).
- Repro (live): Settings > Security & privacy > View checks: dimmed overlay "Confirm this action - This action may remove stored data. Continu[e?]" (text clipped). Continue closes it; nothing runs (no get_security_status / preview_diagnostics call). Same for "Export ZIP".
- Expected: View checks shows the protection checks; Export ZIP previews/saves the redacted diagnostics, no destructive-sounding confirm.
- Fix: in content.slint:29 route names starting with `confirm:` to `root.confirm-action`, everything else to `SettingsMoreState.action-requested(name)` (as the other sections do). Then the results still need a view (BE-SHELL-07/08: run_action discards the returned value). Wrap the body text (`wrap: word-wrap`) so "Continue?" is not clipped.
- Evidence: shots-UI-HSS/z41.png.

### [BROKEN] About: "About Slint" does nothing, and the page shows no app version (UI-HSS-16)
- Where: crates/vx-ui-settings_more/src/lib.rs:285 (`action == "about_slint"` -> `Ok(None)`, comment says the page handles it, but about.slint:13 only forwards the action); about.slint has no version text.
- Repro (live): Settings > About > About Slint: no dialog, no link, nothing logged (screens before/after identical). The page shows "VortexMC / Desktop launcher / Rust + Slint" but no version/build number, so users cannot tell which build they run (Updates also never shows the current version).
- Expected: About Slint opens Slint's AboutSlint widget (std-widgets `AboutSlint`) or the slint.dev page; the version (`env!("CARGO_PKG_VERSION")`, already used by the updater) is shown under the name.
- Fix: add an `AboutSlint {}` popup in about.slint (or open_url via the bridge), and an `app-version` property on SettingsMoreState set from Rust. Note: Slint's royalty-free licence asks for the AboutSlint widget or a "Made with Slint" badge somewhere visible, so the owner may want this checked (licence wording is the owner's call).
- Evidence: shots-UI-HSS/z52.png, z53.png (identical after click).

### [NEEDS FIXING] "Match accent to wallpaper" applies a dark accent that disagrees with the wallpaper's own accent dot (UI-HSS-07)
- Where: crates/vx-ui-shell/src/lib.rs:115-133 (`vx_ui_skin::wallpaper::accent(&sharp)` -> Tokens.accent) vs crates/vx-home/src/appearance.rs cached accents shown as the card dots (crates/vx-ui-settings/src/controller.rs:383).
- Repro (live): Wallpapers -> pick Cherry Grove (card dot purple, accent-cache.json `#55519F`) -> turn on Match accent. The app accent becomes `#B34D01` (dark burnt orange). The selected tab "Wallpapers", sidebar "Appearance" and the toggle become dark orange on purple glass, hard to read.
- Expected: one accent extractor for both, with a minimum lightness so selected text stays readable (the default accent is a light #FFBC79).
- Fix: have the shell use the backend's accent (`list_wallpapers` row `accent`), or clamp HSL lightness to >= 0.65 in vx_ui_skin::wallpaper::accent and use the same function in vx-home. Also note the header logo tint always follows the wallpaper (lib.rs:131), even with Match accent off; owner may want to check that (logo colour is an owner call).
- Evidence: shots-UI-HSS/z16.png (pixel at toggle = #B34D01), /tmp/vxh-44/appearance/accent-cache.json.

### [NEEDS FIXING] Rotation library: scroll fade is a hard-coded dark band over the glass (UI-HSS-08)
- Where: crates/vx-ui-slint/ui/pages/settings/wallpapers.slint (scroll cue `Rectangle { y: 500px ... @linear-gradient(180deg, #14161A00 0%, #14161AFF 100%) }`).
- Repro: Settings > Appearance > Wallpapers with 6 wallpapers: a near-black bar sits under the card grid; with the lighter or purple glass it looks like a dark slab, and the first row's labels remain as a cut sliver above the scrolled row (z15).
- Expected: fade that matches the glass, or a mask/clip with no opaque colour.
- Fix: use a gradient to `Tokens.glass`-ish translucent colour, or drop the band and rely on the scroll bar; also the card's fallback id is "cherry-dusk" in wallpaper-card.slint while the fixture/backend id for the similar image is "cherry-grove" (check the fallback ids).
- Evidence: shots-UI-HSS/z12.png, z15.png.

### [NEEDS FIXING] Audit log: leaving and reopening keeps the old search invisible; says "No audit events" while events exist (UI-HSS-15)
- Where: crates/vx-ui-settings_more/src/page.rs:17,283-287 (`AUDIT_QUERY` persists in Rust) vs audit.slint:23 (`query` is a local property that resets to "" when the section is re-created).
- Repro (live): Audit log -> type "zzz" ("No matching events") -> Security -> View activity: the search box is empty but the list is still filtered, and the empty text now reads "No audit events" although "Clear caches" exists.
- Fix: bind the TextInput to a SettingsMoreState property (audit-query) or clear AUDIT_QUERY in `section_opened`.
- Evidence: shots-UI-HSS/z4849.png (top: filtered with zzz; bottom: after reopening).

### [NEEDS FIXING] Updates: "Check now" has no busy state and can be pressed repeatedly; the error gives no reason (UI-HSS-17)
- Where: crates/vx-ui-slint/ui/pages/settings_more/updates.slint:25 (button has no disabled/busy binding); crates/vx-ui-settings_more/src/page.rs:291-296 spawns a new worker per click.
- Repro (live): Updates > Check now: for ~3 s the page still says "Updates are not checked yet" and the button looks idle; then "Could not check for updates" with no hint (offline). Each extra click starts another check thread.
- Fix: add `update-checking` to SettingsMoreState, show "Checking..." and disable the button while it runs; put the bridge error's message (e.g. "No internet connection") under the status line.
- Evidence: shots-UI-HSS/z51ac.png (during check), z51.png (after).

### [NEEDS FIXING] Running server cards are rebuilt every second, so they are very hard to click (UI-HSS-19)
- Where: crates/vx-ui-servers-page/src/page.rs:157-160 (`show_list` builds a brand-new `ModelRc` on every status poll, page.rs:270-284, 1 s timer).
- Repro (live): fake server running (hand-made server folder with a tiny java jar that prints "Done (" and reads stdin) -> My servers: the card needs ~5 quick clicks to open the detail view; two spaced clicks never open it. Each rebuild recreates the card items, so keyboard focus (needed by the Pressable bug UI-HSS-03), hover lift and any press in progress are reset; a press that straddles a rebuild is lost even after UI-HSS-03 is fixed.
- Expected: one click opens the server.
- Fix: keep one VecModel in the page and update rows in place (`set_row_data` for the changed row) instead of `set_servers(model(cards))` on every poll.
- Evidence: shots-UI-HSS/z65.png, z66.png (two clicks ignored while "Running 19s/29s"), z67.png (opened after a burst of clicks).

### [NEEDS FIXING] Server settings always offer "Accept EULA", even when eula.txt already says true (UI-HSS-20)
- Where: crates/vx-ui-slint/ui/pages/servers/settings.slint:69-86 (always shown); no EULA state in the server listing / status JSON (vx-server/src/bridge.rs, store.rs:139-144) or in vx-ui-servers-page.
- Repro (live): server with `eula=true` -> detail > Settings: "Accepting the Minecraft EULA lets this server start..." + Accept EULA button, although it already started fine.
- Fix: add `eula_accepted` to the server listing (store reads eula.txt with `eula::accepted`), show "EULA accepted" (and hide the button) when true.
- Evidence: shots-UI-HSS/z67.png.

### [NEEDS FIXING] Server delete dialog: Escape and outside click do nothing; Delete looks like a normal primary button (UI-HSS-21)
- Where: crates/vx-ui-slint/ui/pages/servers/detail.slint:137-163.
- Repro (live): detail > Delete -> dialog "Delete Test Server? ... cannot be undone." Escape: nothing. Click on the scrim: nothing. The irreversible "Delete" uses the accent `primary` style, same as Start. The scrim covers only the page area, the header stays bright and clickable.
- Fix: FocusScope with Escape -> `delete-cancel()`, scrim TouchArea -> cancel, a `danger` button kind (red, like Settings' Continue), focus Cancel by default.
- Evidence: shots-UI-HSS/z72.png, z73c.png (still open after Escape).

### [NEEDS FIXING] Button and segmented labels are tiny compared with the rest of the UI (UI-HSS-22)
- Where: crates/vx-ui-slint/ui/controls/buttons.slint:66 (Button 13 px), :182 / :257 (Segmented 12 px); settings/controls.slint hint text 14 px.
- What happens: at the default 1600x900 window the page scale makes these ~10-11 px: "New server", "Start", "Stop", "Delete", "Save settings", Console/Settings/Join tabs, Motion style "Lively/Subtle", and the "Takes effect on the next launch" hints, next to 17-19 px row labels. With a dark matched accent (UI-HSS-07) the dark text on dark orange is barely readable.
- Fix: raise Button to 15-16 px and Segmented to 14-15 px (token in tokens.slint, e.g. `Type.control-value`), hints to 15 px.
- Evidence: shots-UI-HSS/z63.png, z66.png, z28.png, z21.png.

### [NEEDS FIXING] Reduce motion: a few loops and delays still run (UI-HSS-23)
- Where: crates/vx-ui-slint/ui/pages/horizon/setup.slint:35 (pulsing ring, no reduced-motion check); pages/instances/card.slint:127 and instances/compact-row.slint:51 (busy dot pulse); stagger delays written as literals (`delay: min(slot, 8) * 25ms/60ms/40ms` in horizon/builds.slint:65, horizon/setup.slint:22, horizon/instances.slint:19/32, skin/skin-card.slint:44-45) keep the delay when durations are 0.
- Live check: with Reduce motion on, page switches are instant (frames rq-grid.png: no slide, no flicker) and most loops (play button, shimmer, server status dots, hero halo) are gated via ControlStyle. Only the items above still animate or appear late.
- Fix: gate those three loops on `!ControlStyle.reduced-motion`, and use `ControlStyle.stagger` (already 0 under reduced motion) instead of literal ms in the delays.
- Evidence: code; shots-UI-HSS/rq-grid.png.

### [NEEDS FIXING] Disk usage: "Screenshots" is always "—" (UI-HSS-24)
- Where: crates/vx-ui-settings_more/src/view.rs:133 asks for a `screenshots` category; crates/vx-content/src/storage_usage.rs:280-295 never reports one (screenshots are counted inside instances).
- Repro (live): Storage > View breakdown: Screenshots "—" although the fixture has screenshots in several instances.
- Fix: either report a `screenshots` category in storage_usage (sum of `minecraft/screenshots` per instance, subtracted from instances) or drop the row. Also there is no way back to Storage from Usage except the sidebar (add a "< Storage" back link like the server detail view has).
- Evidence: shots-UI-HSS/z39.png.

### [NEEDS FIXING] Small Settings polish items (UI-HSS-25)
- Presets: "Theme name" is a text field that is drawn like a centred button (presets.slint:15), nothing says it is editable; Save preset / Reset give no success feedback (Reset also has no confirm or undo for the whole appearance).
- Tab order view has no way back to Interface except the sidebar, and its title stays "Interface".
- Home & startup: row separators missing under "Start on" and "Show splash screen" (startup.slint rows use different show-rule than the grid).
- Settings "Launcher"/"Java"/... titles sit 2 px higher than "Appearance"/"Interface" (settings_more content.slint:22 y:38 vs PageTitle) so the title jumps when switching between the two halves.
- "Keep running on close" can be turned on while "System tray icon" is off; it then does nothing (window_ctl.rs:213 requires both). Disable it or explain.
- Theme > player model off leaves the "Hello, Pablo" text at the same x with an empty gap on the left (home/hero.slint).
- Wallpapers > "Add image" and Presets > Import/Export surface the raw portal error "Choosing a file is not available here. (file portal: /usr/bin/dbus-launch terminated abnormally...)" (environment-specific here, but the developer text should be trimmed to the first sentence).
- Log noise: with Discord Rich Presence on and no Discord, `INFO vx_shell.presence: Discord presence unavailable` is logged every 5-10 s forever (vx-shell/src/presence.rs); log once and back off.
- Evidence: z17.png, z22.png, z26.png, z29.png, z19c.png, /tmp/vx-44.log.

## GOOD (verified live unless noted)
- Glass intensity slider: drag/click saves at once (16 -> 95 -> config), tint follows live; keyboard arrows (code).
- Accent colour picker: swatch click saves (#5B8CFF), Tokens.accent updates app-wide, popup closes; Default hint shown.
- Restore appearance (Reset) restores glass/blur/accent/theme label.
- Wallpaper cards select and persist (cherry-grove) with backdrop cross-fade; scrolling the 6-card library; Match accent toggle saves.
- Background dimming slider wired (app.slint:169 uses it).
- Save preset writes themes/appearance-presets/lakeside.json and the theme list shows it.
- Tab visibility toggles: hiding Accounts updates the header immediately, no overlap or gaps; Home is locked visible; persists after restart.
- Home & startup toggles: Home scenery / Player model save and take effect on Home; splash toggle saves.
- Motion: Lively/Subtle saves; Reduce motion makes page switches instant (no slide), Reduce transparency and Lite mode save and are consumed (app.slint:81-127, controller.rs).
- Launcher toggles (minimize, prefetch, tray, close to tray, Discord) and the Discord detail menu save correctly.
- Downloads: resume menu draws above the hint and saves ("auto"); parallel stepper saves (wrap = known BE-SHELL-06).
- Storage: Back up worlds toggle; Trash retention/limit steppers (known wrap); Disk usage navigation.
- Security: Clear caches / Forget sign-ins / Clear audit log go through the confirm (but see UI-HSS-13/14); Audit log search and kind filter work within one visit.
- Updates: Check now reaches the backend and shows "Could not check for updates" + "Last checked Today, 09:07" offline.
- Settings search filters the sidebar ("jav" -> Java) and restores on clear.
- Persistence: after killing and relaunching only the app (same VORTEXMC_HOME), wallpaper, matched accent, hidden tab, player model, motion style, reduced motion, launcher/download values all came back.
- Servers: empty state, New server dialog (apart from UI-HSS-03/04), Start -> Running with uptime/pulse, console shows output and sends commands ("say hi" echoed), Join tab address + Copy button, Stop -> Stopped, Delete confirm text, list/detail navigation, settings disabled while running with a clear hint.

## Earlier review status (where relevant)
- 06 H1 single instance: a second launch while the first was running on the same home exited instead of opening a second copy (observed by accident during the restart test); looks fixed, not deeply verified.
- 06 M10 destructive one-click actions: server delete now has a confirm (but UI-HSS-21); Settings destructive actions use the confirm overlay (but UI-HSS-14 makes it leaky).
- Summary item 17 "last checked in Settings": present (Updates shows Last checked).
- Other earlier items are outside this area.
