# UI-HOME review (window chrome, header, Home, Downloads/Notifications panels, global dialogs, keyboard)

(in progress — written incrementally)

## Findings (raw, being sorted)

### [BROKEN] Home selection is never saved: set_config rejects `home_selected_instance_id`  (UI-HOME-01)
- Where: crates/vx-ui-home/src/lib.rs:408-418 (persist_selection), crates/vx-ui-panels/src/page.rs:406-410, vx-core/src/config/mod.rs:233
- Repro: click Cherry Grove card -> it becomes selected; click Discover then Home -> Northstar is selected again. /tmp/vx-41.log: `WARNING vortexmc.api: set_config failed: Unknown setting: home_selected_instance_id` on every pick. The error is swallowed (`|_| {}`).
- Expected: the picked instance stays selected across route changes and restarts (Home reloads on every route "home").
- Fix: add `home_selected_instance_id: String` (default "") to the vx-core config schema (and its validation table), or store it in a UI-state file; surface/log the error in the done callback.

### [BROKEN] Picking a never-played instance in the instance picker leaves Home with no selected card and a hole  (UI-HOME-02)
- Where: crates/vx-ui-pages/src/home.rs:223-236; crates/vx-ui-slint/ui/pages/home/recent_rail.slint:190-203
- Repro: open the picker (chevron by the big title), click "Create Workshop" (the seeded instance with no last_played). Result: all five rail cards become compact, the first slot is a 540 px empty gap, no Play button anywhere. Screenshot shots-UI-HOME/pick6-after.png.
- Cause: `recent` holds only played instances (capped at 5, vx-ui-home lib.rs:486-490); on_select_instance only reorders when the id is in `recent`, but sets selected_id anyway; the slint `chosen` test then matches no card while x positions still assume slot 0 is wide.
- Expected: the picked instance takes the big slot with its Play button.
- Fix: in on_select_instance, when the id is not in `recent`, take the row from `state.get_instances()` and insert it at 0 (drop the last if > 5); same in vx-ui-home::from_instances/combine for a configured id outside the recents.

### [BROKEN] Picker's "create" row is labelled "Create Workshop" (copied from a mockup instance name) and only switches tabs  (UI-HOME-03)
- Where: crates/vx-ui-slint/ui/pages/home/instance_picker.slint:76-78; host/home.slint:224 (`create-instance => { Nav.go("instances"); }`)
- Repro: open picker: the list ends with "Create Workshop" twice — the first is the real seeded instance, the second the hard-coded action row. Screenshot shots-UI-HOME/picker.png.
- Expected: an action row such as "+ New instance" (visually distinct, icon) that opens the create-instance flow.
- Fix: change the label (and add a plus glyph / divider); route to the Instances page *and* open its create dialog (InstancesState create flow) instead of a bare Nav.go.

### [BROKEN] After any pick from the instance picker, the big card's Play button and title are dead (invisible ghost panel swallows the pointer)  (UI-HOME-04)
- Where: crates/vx-ui-slint/ui/pages/home/ghost.slint:101-123,147 (PickGhost.active is set true and never reset), widgets/frost.slint:72-75 (every FrostPanel has a full-size `light-ta` TouchArea), host/home.slint:220-223.
- Repro: open the picker, pick any row. Afterwards hovering the Play button no longer lightens it (pixel stays #FFBC79), press-and-hold shows no inset/ripple, clicks do nothing; the title/chevron (picker) is dead too. Restart the app (no picker use) -> hover gives #FFE2A6 and Play works. Evidence: shots-UI-HOME/press-mont.png, press-mont2.png (hold 250/800 ms, nothing), sheet-play.png.
- Cause: the PickGhostView stays `visible` (active never cleared) at opacity 0 exactly over the big card slot (to-x 0, to-y 461, 540x394); its FrostPanel's light TouchArea is on top of the rail and eats press/hover.
- Fix: clear `PickGhost.active` when the flight ends (a Timer of ControlStyle.slow in PickGhostView, or `visible: ... && !root.go-done`), and give the ghost `light: false`. Also consider `light: false` on any decorative FrostPanel that sits over interactive content.

### [BROKEN] "Next wallpaper" button on Home is not wired  (UI-HOME-05)
- Where: crates/vx-ui-slint/ui/pages/home/recent_rail.slint:51 -> host/home.slint:44 `HomeState.next-wallpaper()`; no `on_next_wallpaper` anywhere in crates/vx-ui-pages/src/home.rs (grep: only vx-shell registers the backend method `next_wallpaper`, vx-home/src/appearance.rs:316).
- Repro: click the picture button in the frosted pill: the glyph area flashes, wallpaper never changes (shots-UI-HOME/sheet-wall.png, 2 s recording), nothing in the log.
- Fix: in vx-ui-pages/src/home.rs attach: `state.on_next_wallpaper(move || b.spawn("next_wallpaper", vec![], |_| {}))` (the appearance config event then drives the blur/wallpaper listener); surface errors as a toast.

### [BROKEN] A launch error on Home replaces the whole rail with "Could not load recently played"  (UI-HOME-06)
- Where: crates/vx-ui-pages/src/home.rs:10-13 (`play_notice` writes HomeState.error-text), recent_rail.slint:151-169.
- Repro: Play on Northstar (Horizon not installed) -> after ~0.4 s the five cards disappear and a panel titled "Could not load recently played" says "Install Horizon on the Horizon page first" with a Retry button (shots-UI-HOME/launch-err.png). Retry reloads the rail. The paging/wallpaper pill stays enabled over the error.
- Expected: the rail stays; the launch error appears as a toast (with an action "Open Horizon") or inline under the Play button.
- Fix: route `play_notice` to the toast service (vx-ui-shell/src/toasts.rs) instead of error-text; keep error-text for real load failures only.

### [NEEDS FIXING] A failed launch only turns the button into "Try again" with no reason anywhere  (UI-HOME-07)
- Where: play_flow.rs (game event -> PlayState::Failed); Home has no crash line; Notifications panel stays "You're all caught up".
- Repro: select Cherry Grove (vanilla, offline/no files), Play -> some seconds later the button says "Try again" (shots-UI-HOME/van-state.png). No toast, no notification, nothing in /tmp/vx-41.log.
- Fix: show the `crash_line`/failure reason as a toast or a one-line caption under the Play button on Home (the Instance page already has it), and add a notification for failed launches.

### [NEEDS FIXING] Recent-rail paging can never show anything new; it only rotates the same four cards  (UI-HOME-08)
- Where: vx-ui-home/src/lib.rs:486-490 (`take(5)`), vx-ui-pages/src/home.rs:258-282, recent_rail.slint:191 (`visible: i < 5`).
- Repro: click › : Cherry Grove moves from slot 2 to slot 5, nothing else (shots-UI-HOME/sheet-pagenext.png). Recents are capped at 5 and all 5 are always visible.
- Fix: keep up to N (e.g. 15) recents in the model and page through them 4 at a time, or hide the ‹ › buttons when recent.len() <= 5. (Owner may prefer hiding.)

### [NEEDS FIXING] Selecting a card reorders the rail by click history, not by "recently played"  (UI-HOME-09)
- Where: vx-ui-pages/src/home.rs:228-233.
- Repro: start (Northstar, Cherry, Better, Sky, Winter). Click Better Adventures -> order becomes Better, Cherry, Northstar... Actually after clicking Cherry then Better: Better, Cherry, Northstar, Sky, Winter — Northstar (played 12 min ago) is now behind Cherry (yesterday).
- Fix: after moving the picked card to the front, sort the rest by last_played (keep last_played in HomeInstance or rebuild from the view model).

### [NEEDS FIXING] Selected card title is cut to 230 px: "Cherry G…", "Better A…"  (UI-HOME-10)
- Where: pages/home/instance_card.slint:126-130 (title Text width 230px inside a 270px box on a 540px card, chevron at x 244).
- Repro: select Cherry Grove / Better Adventures (shots-UI-HOME/selmont.png, sheet-selB.png).
- Fix: size the title row to the card (width: parent.width - 58px - 34px for the chevron, chevron placed after `min(title.preferred-width, max)`), or step the font down for long names.

### [NEEDS FIXING] Card entrance / page-in animations of the rail never replay; selection and paging are instant swaps  (UI-HOME-11)
- Where: recent_rail.slint:193-200 (`shown` set in init), instance_card.slint:55-56 (settle veil with a 16 ms timer).
- Repro: record a selection or a › page (sheet-selB.png, pn-detail.png frames 008-011): the cards swap content in one frame. Slint reuses the repeater instances when `set_recent` swaps the model with the same row count, so `init` never runs again and `page-dir * 48px` is never seen; the veil only reaches ~3% darkness because the timer flips it back after 16 ms while the dip animates over 280 ms.
- Fix: drive the entrance from a serial (e.g. `HomeState.rail-serial` bumped by Rust on page/select and keyed `for k in [serial]`), and make the settle timer `ControlStyle.fast` long.

### [NEEDS FIXING] Short clicks inside Flickable-hosted controls are intermittently lost  (UI-HOME-12)
- Where: Home rail (recent_rail.slint:186 `Flickable { interactive: true }` whose content never overflows), notifications list (pages/panels/notifications.slint:56), Slint 1.19.1 Flickable FORWARD_DELAY (100 ms press delay, replay on release).
- Repro (xdotool): an instant click (press+release < 20 ms) on Play or a notification row never fires; 80-150 ms presses fire sometimes (notification row 2: 150 ms failed, row 3: 120 ms worked); 300 ms always works. Real mice are usually 60-120 ms, touchpad taps shorter.
- Fix: the rail does not scroll, so replace its Flickable with a plain Rectangle; for lists that scroll, keep Flickable but verify on hardware (or file upstream).

### [NEEDS FIXING] Notification rows: the dismiss × flickers and can't be clicked; icon/tone/body ignored; clicking a row only marks it read  (UI-HOME-13)
- Where: pages/panels/notifications.slint:139-147 (`visible: row.has-hover`), :90-95 (ItemIcon from the title letter), vx-ui-panels/src/page.rs:376-381 (activate = mark_read only).
- Repro: seed notifications (crash, download, duplicate); hover a row -> × appears; move onto the × -> it disappears (row loses hover because the × is a sibling on top), next pixel it reappears (shots-UI-HOME/n-hov2.png). Clicking it did not dismiss. Rows show a letter avatar ("N", "F", "T") instead of the kind icon (crash/download/duplicate are indistinguishable), and the body ("Exited with code 1 after 42 s") is never shown (shots-UI-HOME/notif3-open.png). Clicking "Northstar crashed" just marks it read; it does not open the instance/Analyze although the item carries action `analyze`.
- Fix: `property<bool> hot: row.has-hover || x-btn.has-hover` (same pattern as instance_card `hovered`); use `item.icon`/`item.tone` (already provided by vx-ui-panels views.rs) and show `item.body` as a second line; on activate, run the item's action (open_instance/analyze/repair/view_update) then mark read.

### [BROKEN] Escape does not close the header popovers (Notifications/Downloads/Account/Refresh)  (UI-HOME-14)
- Where: pages/panels.slint:152-158 (`keys.focus()` only in init; PanelsHost is created at start-up so the FocusScope loses focus at the first click and never gets it back when a panel opens).
- Repro: open Notifications with the bell, press Escape -> stays open (shots-UI-HOME/notif-esc.png). Outside click closes it (works).
- Fix: call `keys.focus()` in `changed active-panel => { if active-panel != "" { keys.focus(); } }`, and restore focus to the opener on close.

