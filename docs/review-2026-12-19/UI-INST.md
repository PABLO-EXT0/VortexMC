# Instances list + Instance page review (UI-INST)

Reviewer UI-INST. I clicked through the release build on Xvfb :42 (fixture home /tmp/vxh-42, window 1600x900) and traced the code. Screenshots: /home/user/review/shots-UI-INST/ (the `-s.png` files are 60% scaled).

**Summary: CRUCIAL 1 · BROKEN 11 · NEEDS FIXING 14 · GOOD 9**

Cross-cutting issues I confirmed live but did not re-grade: Pressable buttons need two clicks (UI-DSA-06). This hit Save changes, Create backup, Play, the segment tabs and the "..." triggers. Errors from Play are invisible on the Instances list and the Instance page (BE-GAME-04).

Harness note: under Xvfb the X keyboard focus sometimes drops, and then typed keys go nowhere. `xdotool windowfocus` fixes it. Early "typing / Escape does nothing" results came from this, and I retested them.

## Findings

### [CRUCIAL] There is no way to create, duplicate or manage an instance from the list (UI-INST-01)
- Where: crates/vx-ui-slint/ui/host/instances.slint:36 (`create-requested => Nav.go("discover")`). crates/vx-ui-discover/src/controller.rs:196-198 (`on_create_instance_request` goes back to "instances"). InstancesState has only changed/launch/stop/retry (host/instances.slint:15-18).
- What happens / repro: Instances > "New instance" opens Discover. Discover's create-instance action goes back to Instances, so the two pages loop. `create_instance` (vx-content/src/bridge.rs:193) has no UI caller. Cards and rows have no right-click or "..." menu. Rename and delete exist only on the instance Settings tab, and duplicate exists nowhere (no backend method either).
- Expected: a create flow (name, Minecraft version, loader) and per-instance actions on the list (open folder, duplicate, rename, delete).
- Suggested fix: the owner needs to decide the create UX (dialog or page, which pickers) and whether cards get a context menu. Then add a create dialog that calls `create_instance`, and add a card "..." menu in instances/card.slint and compact-row.slint.
- Evidence: 30-list-s.png. The code paths above.

### [BROKEN] No instance-page confirmation has buttons, so no destructive action can be finished (UI-INST-02, root cause UI-DSA-14)
- Where: app.slint:261 (`ConfirmDialog` driven by InstanceMoreState) and controls/confirm-dialog.slint:20-26.
- What happens / repro: Content > Plain Mod > "..." > Remove opens "Remove Plain Mod?" with an empty card and no Cancel or Remove button. Settings > Delete instance does the same ("Delete this instance?"). Only × and Escape work. The same dialog blocks Remove mod/pack/shader, Delete world/screenshot/backup, Restore backup, Delete instance, and the risky-settings confirm. Files stay unchanged.
- Expected: Cancel and Confirm buttons at the bottom-right of the card.
- Suggested fix: same as UI-DSA-14. Place the buttons against the card size, not DialogFrame's `parent.width/height`.
- Evidence: 37-remove-confirm-s.png, 54-delete-s.png, 55-delete-esc-s.png.

### [BROKEN] The launch-blocked dialog has no Cancel / Launch anyway / Fix buttons (UI-INST-03)
- Where: crates/vx-ui-slint/ui/controls/launch_blocked_dialog.slint:36-105.
- What happens / repro: Instances > Play on Better Adventures (second click) opens "The game may not start / 2 problems…". Only the first finding is visible, its detail floats about 100 px below its title, and there are no buttons. The ScrollArea height (`parent.height - 226px`), the status line and the button row (`parent.height - 66px`) are all computed against DialogFrame, which is the whole window, so they fall outside the 560x380 card. With Launch anyway unreachable, the only ways to start the game are Ignore warning or Safe mode.
- Expected: the findings list fits the card, and the buttons sit at its bottom.
- Suggested fix: use the card's size (expose it from DialogFrame, or put the content in a layout inside the card). Do it together with UI-INST-02.
- Evidence: 92-blocked-s.png.

### [BROKEN] Saves tab: no button inside the world, screenshot, server or backup cards and rows responds to clicks (UI-INST-04)
- Where: crates/vx-ui-slint/ui/pages/instance_more/saves_cards.slint:106 (WorldCard), :155 (ShotCard), ~:210 (ListRow), and widgets/motion.slint:65-95 (Pressable).
- What happens / repro: Saves > Worlds > "Back up" does nothing after 5 clicks or a 300 ms press. No backup, no task, no notification, and the backend never sees a call (launcher.log has no failure, while other failed calls are logged). The "..." triggers on worlds and servers never open (MoreTrigger never turns accent). Join, Restore and View go the same way. Hover does reach them.
- Root cause: each card wraps its whole body in `card := Pressable {}`. Pressable puts @children in `body`, then declares its own TouchArea `ta` and FocusScope `fs` after it, so they sit on top of the nested SaveButton and MoreTrigger and take every click. WorldCard and ListRow have no `clicked` handler. The Diagnostics buttons, which are not nested in a Pressable, work.
- Expected: Back up, Join, Restore, View and the menus fire.
- Suggested fix: in saves_cards.slint, move the action button and MoreTrigger out of `card` (as siblings declared after it), or give Pressable an option where its children are hit-tested above `ta`.
- Consequence: Delete world/screenshot/backup, Restore, Remove server and Join server can't be reached at all.
- Evidence: 64-worlds-s.png, 71-74-srvmenu*.png, 75/76/77-wmenu*.png, 78ab.png (hover works).

### [BROKEN] Errors from Content-tab actions are never shown (UI-INST-05)
- Where: crates/vx-ui-pages/src/instance.rs:292-299 (`finish` writes Err into `InstanceState.save_error`). That property is only declared at host/instance.slint:53 and no .slint draws it. `operation-state` is set only by instance/versions.rs, so "Checking…" never shows either.
- What happens / repro: Northstar > Content > Build profile > Dev. The menu closes, the value snaps back to Performance, and nothing is shown. launcher.log says "horizon_native_set_profile failed: Nightly instances play unmodified Horizon, so mods cannot be added. Use Convert to Native…". Toggle, remove, add, export, check updates, open folder and base build fail the same silent way.
- Expected: an inline error line or a toast.
- Suggested fix: draw `save-error` in pages/instance.slint (a dismissible strip under the header), or send it to the ToastStack. Set operation-state around CheckUpdates and Export.
- Evidence: 90-profile-dev-s.png, /tmp/vxh-42/logs/launcher.log.

### [BROKEN] Errors from Saves and Diagnostics actions show only on the Settings tab (UI-INST-06)
- Where: crates/vx-ui-instance_more/src/page.rs:271-283. `finish()` puts Err into `InstanceMoreState.save_error`, which only settings.slint:229 draws, and `load_section` clears it.
- What happens: a failed Back up, Join, Open folder, Safe mode, Run check, Ignore, Add or Remove gives no feedback. Successes with `After::Nothing` give no feedback either.
- Suggested fix: add a status/error line to SavesPanel and DiagnosticsPanel (or use toasts), and show a short success confirmation for Back up and Join.

### [BROKEN] The Screenshots gallery never shows the picture (UI-INST-07)
- Where: crates/vx-ui-instance_more/src/lib.rs:254 (`thumb: text(v, "icon")`). vx-content/src/screenshots.rs:174 returns `{"id","name","taken","size","width","height","hdr","thumb": bool}`, with no icon or path.
- What happens: each card shows a "?" letter tile, even though the 640x360 PNG is valid.
- Suggested fix: in parse(Tab::Screenshots), build the image path from the instance's screenshots folder plus `name` (or the thumbnail path when `thumb` is true), and decode it off the UI thread.
- Evidence: 67-shots-s.png, 68-shot-hover-s.png.

### [BROKEN] After "Create backup" the list still says "No backups yet" (UI-INST-08)
- Where: crates/vx-ui-instance_more/src/page.rs:306-308 (`After::Reload("Backups")`). backup_instance returns a task id right away (vx-content/src/bridge.rs ~389).
- What happens / repro: Saves > Backups > Create backup (second click). The zip is written (backups/better-adventures-44e0a7/20261219-090451-1f1d.zip), but the list reloads before the task ends and stays empty.
- Suggested fix: subscribe to the task and reload on `done`, as verify_game_files does (page.rs:404-470). Show "Backing up…" in the meantime.
- Evidence: 62-createbk2-s.png, 63-createbk3-s.png.

### [BROKEN] Servers: "Add server" and "Edit" do nothing (UI-INST-09)
- Where: page.rs:309-310 (`_ => {}`, comment: "needs a name and address form"). row_menu_action (page.rs:344-401) has no ("Servers","Edit") arm.
- What happens: the header button and the menu item are dead. lib.rs `add_server` and `update_server` are never called, though the backend supports both (vx-content/src/bridge.rs:654).
- Suggested fix: add a small name/address dialog and call add_server / update_server, or hide both controls until that exists.
- Evidence: 70-addserver-s.png.

### [BROKEN] Screenshots: "View" and "Save as…" do nothing (UI-INST-10)
- Where: row_action (page.rs:314-342) has no "Screenshots" arm. row_menu_action has no ("Screenshots","Save as…") arm, though lib.rs:752 `save_screenshot` (`save_screenshot_as`) exists.
- Suggested fix: View opens the image (or a lightbox), and Save as… calls `save_screenshot`. (Both are also blocked by UI-INST-04.)

### [BROKEN] Settings > Appearance preset is decoration only (UI-INST-11)
- Where: settings.slint:181-201 and :255-260 (options hard-coded as ["Automatic","Dark","Dim"]). The value is not part of `dirty` (settings.slint:177), and page.rs:608 ignores `_appearance`.
- What happens / repro: picking "Dim" changes the field, Save changes stays disabled, nothing is stored, and the value carries over to other instances. Meanwhile InstanceState already has `appearance-preset-ids/names` filled from list_appearance_presets and a `set-appearance-preset` callback wired to update_instance (vx-ui-pages/src/instance.rs:278-290, :441-452), but no .slint calls them.
- Suggested fix: feed the dropdown from InstanceState's ids/names and call `set-appearance-preset` on pick (or include it in the save patch), and load the current value when Settings opens.
- Evidence: 52-appearance-s.png, 53-java-s.png.

### [BROKEN] The sort popup can't be closed with Escape, and outside clicks mostly don't close it (UI-INST-12)
- Where: instances/toolbar.slint:51-58. The Escape handler is on `sort-focus` with `focus-on-click: false`, so after a mouse click it never has focus. The page's close-on-outside TouchArea (instances.slint:58) sits under the list FrostPanel and BouncyScroll, which take the clicks.
- What happens: only re-clicking the trigger or picking an option closes it. Bare gaps between panels also close it.
- Suggested fix: give the popup its own FocusScope that takes focus when it opens and handles Escape. Put a full-page transparent TouchArea above the list while `sort-open` is true.
- Evidence: 07-sort-esc-s.png, 08-sort-outside-s.png.

### [NEEDS FIXING] Instances toolbar glyphs are off-centre, and the search text is top-aligned (UI-INST-13)
- Where: toolbar.slint:33 (search icon y 9 in a 48 px field; should be 13.5), :37 (TextInput has no `vertical-alignment: center`), :69 ("New instance" plus at y 9.5; should be 14.5).
- Evidence: 30-list-s.png, 14-search-s.png.

### [NEEDS FIXING] Broken-folder rows: their buttons are never wired, and the rows don't scroll (UI-INST-14)
- Where: InstancesHost does not bind `repair-requested` or `remove-requested` (host/instances.slint). `actionable` is hard-coded to false (vx-ui-instances/src/lib.rs:215). The rows are drawn outside BouncyScroll at a fixed y (instances.slint:117), so with more than 6 instances they fall off the 653 px panel.
- Suggested fix: move the rows inside the scroll content and add them to `content-height`. Wire repair/remove once ids exist, or explain why they are disabled.

### [NEEDS FIXING] Servers > Remove deletes the entry right away, with no confirmation (UI-INST-15)
- Where: page.rs:388-393. Every other destructive row action asks first.
- Suggested fix: wrap it in `confirm::ask`, after UI-INST-02 is fixed.

### [NEEDS FIXING] Non-Horizon instances show an empty 80 px band on the Content tab (UI-INST-16)
- Where: content.slint:121-136. HorizonBar is hidden but `grid-top` stays 252 px.
- Evidence: 34-ba-content-s.png. Suggested fix: when `!is-horizon`, move the "Installed" row and the grid up by about 90 px.

### [NEEDS FIXING] The instance card's cover image isn't clickable (UI-INST-17)
- Where: instances/card.slint:113. `card-area` only records the press position, and only the text block below opens the instance. Suggested fix: add `clicked => { root.open-requested(root.instance-id); }`.

### [NEEDS FIXING] Settings text inputs show no focus ring (UI-INST-18)
- Where: the SettingsInput / MemoryInput components in instance_more/settings.slint. Typing into "Instance name" shows no accent border (49-name-typed2-s.png), unlike SearchField.

### [NEEDS FIXING] Rename: the page header keeps the old name after Save (UI-INST-19)
- Where: page.rs:491-511. Settings save runs `After::Reload("Settings")` only.
- What happens: instance.json has "Better Adventures X", but the header still shows "Better Adventures" until the page is reopened (51-saved2-s.png). The Instances list does update (83-list-after-rename-s.png).
- Suggested fix: after a successful save, also refresh InstanceState (instance.rs `show_live`).

### [NEEDS FIXING] The mod information panel shows blank and stale fields (UI-INST-20)
- Where: instance/mod_information.slint:32-35 and vx-ui-pages/src/instance/content.rs `apply_detail`.
- What happens: Game version and Build are empty with no "Unknown" fallback. File reads "mods/plain-0.1.jar" for a disabled mod whose file is `plain-0.1.jar.disabled`. The full-height card is about 60% empty.
- Evidence: 39-info-s.png.

### [NEEDS FIXING] Diagnostics: after Ignore, the list keeps its old scroll position (UI-INST-21)
- Where: diagnostics.slint:149 (ScrollArea `scroll-y` is never clamped when `shown-rows` shrinks).
- What happens: with 2 warnings left, only 1 row shows and the other is scrolled out of sight above (82-ignore2-s.png).

### [NEEDS FIXING] Diagnostics wording is inconsistent and the panel heights are fixed (UI-INST-22)
- What happens: the summary says "3 errors", the tab says "Warnings 3", and the buttons say "Ignore warning" (79-diag-s.png).
- Where: instance_more.slint:61 fixes the panel heights at 384/404/432 px, so only about 2 findings show while half the window below stays empty.
- Suggested fix: derive the heights from the window (as InstancePage does), and use one term per severity.

### [NEEDS FIXING] A nightly Horizon instance shows native-only mod controls (UI-INST-23)
- What happens: Northstar shows Runtime "Horizon native", Build profile, Build mods and Add mods, and the backend rejects them all ("Nightly instances play unmodified Horizon…").
- Suggested fix: HorizonBar (horizon_bar.slint, horizon_controls.rs) should show the real runtime and offer "Convert to Native".

### [NEEDS FIXING] Diagnostics "Check history" is a stub (UI-INST-24)
- Where: diagnostics.slint:63 ("no data source yet").
- What happens: it shows "No checks recorded yet" directly under "Last check: Just now" (88-history-s.png). Either feed it from health.db or hide the tab.

### [NEEDS FIXING] Instances view, sort and filter reset on every restart (UI-INST-25)
- Where: vx-ui-pages/src/instances.rs:140. `changed` only re-filters, so each start is back to cards / Recently played / All. Suggested fix: store them in config.

### [NEEDS FIXING] Backup labels are only the instance name (UI-INST-26)
- What happens: the label is "Better Adventures X", with no date or kind. Several backups can only be told apart by their relative age.

## GOOD
- Instances list: the entrance stagger, card hover lift with cover zoom, filter pill and underline slide, compact view, search filtering, the empty "No instances match" state, and sort options re-ordering the list all work (02-17*.png from the earlier attempt, 30-list-s.png).
- The instance page tab underline springs between tabs, and tab bodies fade and rise in (SectionSwap). Back returns to the list.
- Overview: stats, health card (tone and icon), and the Details panel for both Horizon and modded instances. "Open health" jumps to Diagnostics (22-northstar-overview-s.png, 86-ba-overview-s.png, 87-openhealth-s.png).
- Content: one click flips the mod toggle (the file becomes plain-0.1.jar.disabled and back), the tile dims, and the "..." menu opens with Open folder / Information / Remove (35/36-*.png). The resource-pack toggle writes `resourcePacks:["vanilla","file/Autumn Birch.zip"]` to options.txt. The sub-tab underline springs. Empty states are designed.
- Mod information: the toggle works and "Back to list" works (40-info-toggle-s.png).
- Build profile dropdown: it opens with a check on the current value and a pop animation (89-profile-s.png).
- Settings: the rename is saved to instance.json, Save stays disabled until something changes, and Cancel reloads (51-saved2-s.png).
- Diagnostics: Ignore warning moves the finding to Ignored and updates the counts. The list scrolls with the wheel (82-ignore2-s.png).
- Servers: the ping result shows inline ("Could not find that address.") (69-servers-s.png).

## Earlier review status (2026-12-18, areas 06 and 04)
- H3 "Ignore warning always fails": **fixed** (works live).
- H4 "Red finding makes instance unplayable / no Launch anyway": the dialog now exists in code, but it is **still effectively present**, because the dialog has no buttons (UI-INST-03).
- M5 "Instance page loads have no newest-wins check": **fixed** (OVERVIEW_LOAD generation in vx-ui-pages/src/instance.rs:25, :207-240).
- M7 "Risky Java/JVM args auto-confirmed": **fixed in code**. It sends `confirmed=false` and shows a confirm on `confirm_required` (page.rs:491-511). That confirm has no buttons (UI-INST-02), so a risky save can't be finished.
- M10 "Destructive one-click actions with no confirmation": **fixed in code** for delete instance/world/screenshot/backup and restore, but every one of those dialogs has no buttons (UI-INST-02). Servers > Remove still has no confirmation (UI-INST-15).
- L2 "settings_patch silently saves 4096 MB": **fixed** (lib.rs:434-466 validates and returns an error).
- L3 "Appearance preset dropdown always empty": the loader is **fixed** (instance.rs:258-290 reads `presets`), but the Settings dropdown never uses it (UI-INST-11).
