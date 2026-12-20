# Shell / UI-controller review (BE-SHELL)
Scope: vx-shell, vx-ui-shell, vx-ui-core, vx-ui-bridge, vx-ui-frame and the Rust page controllers (vx-ui-pages, -home, -instances, -instance, -instance_more, -discover, -settings, -settings_more, -accounts, -skin, -panels, -downloads, -notifications). Static review at 21dde7f (PR 39 tip). Callback coverage checked by script over every `export global` in crates/vx-ui-slint/ui.
Summary: CRUCIAL 1 · BROKEN 10 · NEEDS FIXING 16 · GOOD 17

## Findings

### [CRUCIAL] Settings stepped values wrap from max to min on one click: trash retention 90 -> 1 day, trash limit 100 GB -> 256 MB, auto backups kept 20 -> 1  (BE-SHELL-06)
- Where: crates/vx-ui-settings_more/src/view.rs:6-13,28-45 (`next_step` wraps "at both ends"); slint rows only ever send `step:<key>:increment` (pages/settings_more/storage.slint:24,25,28; downloads.slint:16); crates/vx-ui-settings_more/src/lib.rs:255-277.
- What happens: the value button is a one-way cycler with no decrement and no confirm. Clicking "Trash retention" at 90 days sets 1 day; "Trash size limit" at 102400 MB sets 256 MB; "Keep the last N automatic backups" at 20 sets 1. The next trash sweep / auto backup then prunes trashed instances/worlds and old auto backups for good. To go back down one step the user has to click through the whole ladder, passing the destructive low values.
- Expected: +/- steppers or a dropdown (the downloads "resume" row already uses a menu), no wrap, and a confirm when lowering a retention value below what is stored.
- Why CRUCIAL: irreversible data loss path, and the control style is a design decision for the owner.
- Fix: clamp instead of wrap in `next_step`; add a decrement affordance (or a dropdown with the ladder values) in storage.slint/downloads.slint; confirm when the new retention would prune existing items.

### [BROKEN] Hiding the window to the tray ends the Slint event loop, so "close to tray" and "minimize on launch" (tray on) quit the launcher  (BE-SHELL-01)
- Where: crates/vx-ui-shell/src/lib.rs:746 (`ui.run()`), hides at :309, :554, :565; crates/vx-shell/src/window_ctl.rs:148-154 (`hide`), :210-223 (`on_closing`).
- What happens: `ComponentHandle::run()` = show + `slint::run_event_loop()` + hide. `run_event_loop` returns when the last window is hidden. Nothing in the workspace calls `run_event_loop_until_quit` (grep). On Windows with tray + close_to_tray, the close button calls `w.hide()` -> loop exits -> `on_exit` -> `app.stop()`; the process ends and the tray icon goes with it. With `minimize_on_launch` + tray, `on_game("running")` hides the window -> same exit, right after the game starts (and per BE-GAME-01 the exit kills running games).
- Expected: window hidden, launcher keeps running in the tray.
- Fix: in vx-ui-shell `run`: `ui.show()?; slint::run_event_loop_until_quit()?; ui.hide()`; make the real quit paths (`WindowCmd::Destroy`, close accepted in `on_close_requested`/"close" action when `closer()` is true, tray Quit) call `slint::quit_event_loop()`. Windows-only (tray is only real there), so verify on Windows.
- Evidence: static; no `until_quit` anywhere (`grep -rn run_event_loop crates` is empty).

### [BROKEN] Home "Next wallpaper" button does nothing  (BE-SHELL-02)
- Where: crates/vx-ui-slint/ui/pages/home/recent_rail.slint:51 -> host/home.slint:44 `HomeState.next-wallpaper()`; no `on_next_wallpaper` anywhere in Rust.
- Repro: Home -> picture icon between the rail arrows -> nothing.
- Fix: in crates/vx-ui-pages/src/home.rs register `HomeState::on_next_wallpaper` -> `bridge.spawn("next_wallpaper", ...)` (backend exists, vx-home/src/appearance.rs:316, and it emits `wallpaper_changed`, which the shell already follows, vx-ui-shell/src/lib.rs:345). Surface the error (e.g. "No wallpapers are available.").

### [BROKEN] Settings > Security "View checks" and "Export ZIP" open a "may remove stored data" confirm whose Continue does nothing  (BE-SHELL-07)
- Where: pages/settings_more/content.slint:29 (SecuritySection `action-requested(name) => { root.confirm-action = name; }` for every row) and :41 (Continue only handles `confirm:clear_caches`, `confirm:clear_stored_tokens`, `confirm:clear_audit_log`); security.slint:13 (`get_security_status`), :17 (`preview_diagnostics`).
- Repro: Settings > Security & privacy > Protections "View checks" -> dialog "Confirm this action / This action may remove stored data. Continue?" -> Continue -> dialog closes, nothing happens. Same for "Redacted diagnostics / Export ZIP".
- Expected: View checks shows the security status; Export ZIP previews then saves diagnostics (`preview_diagnostics` / `save_diagnostics`, both exist in the backend).
- Fix: in content.slint only route `confirm:*` names to `confirm-action`, pass the rest to `SettingsMoreState.action-requested`; then show the results (see BE-SHELL-08).

### [BROKEN] Several Settings actions call the backend and throw the answer away: Release notes, Show log, Open trash, View checks, diagnostics  (BE-SHELL-08)
- Where: crates/vx-ui-settings_more/src/page.rs:56-73 (`run`: `action(&b).err().map(..)`, the Ok value is dropped) with run_action (lib.rs:279-338) for `get_release_notes` (updates.slint:28), `get_log_tail` (about.slint:12), `open_trash`->`list_trash` (storage.slint:29), `get_security_status`, `preview_diagnostics`; `about_slint` is a `noop` (lib.rs:285).
- What happens: the click reloads the page and nothing new appears. "What changed", "Show log", "Open trash", "About Slint" are effectively dead buttons.
- Fix: give these actions a result surface (a sheet/dialog in SettingsMoreState: release notes text, log tail, trash list with restore, security checks) and keep the Ok value in `run`. Open trash could instead navigate to a trash view if one exists.

### [BROKEN] Instance > Saves > Servers: "Add server" button does nothing  (BE-SHELL-11)
- Where: pages/instance_more/saves.slint:22 (label "Add server"), :96-97 and the empty-state button :134 -> `InstanceMoreState.header-action("Servers")`; crates/vx-ui-instance_more/src/page.rs:294-308 falls to `_ => {}` ("needs a name and address form, which the page does not have yet").
- Repro: open any instance -> Saves -> Servers -> "Add server" (or the empty state's button) -> nothing.
- Expected: a small name + address form that calls `add_server` (helper already exists: vx-ui-instance_more/src/lib.rs:732; backend vx-content/src/bridge.rs:654).
- Fix: add the form to saves.slint (or reuse the confirm dialog with two fields) and route it to `crate::add_server`, then `After::Reload("Servers")`. Until then hide the button for Servers. (Related: BE-CONTENT-02 lists unused bridge methods.)

### [BROKEN] Clicking a notification only marks it read; its action (open instance, analyze crash, repair, view update, world trash) never runs  (BE-SHELL-14)
- Where: crates/vx-ui-panels/src/page.rs:375-381 (`on_notification_activate` -> `ctl.mark_read` only); crates/vx-ui-panels/src/views.rs:363-385 (`NotificationIntent` / `notification_intent` are defined and tested but have no caller anywhere: `grep -rn notification_intent crates` hits only views.rs).
- Repro: get a crash / update / "open instance" notification -> bell -> click the row -> it turns read, nothing opens.
- Expected: the row opens what it is about (crash -> instance Diagnostics, update -> Settings > Updates, open_instance -> instance page, world trash -> trash view).
- Fix: in `on_notification_activate`, look up the row's `action` (keep it in the panel model alongside the id), map with `notification_intent`, then `Nav.open-instance(id, "diagnostics")` / `Nav.go("settings")` + section, etc.; mark read as now. Reuse it for toast actions (BE-SHELL-03).

### [BROKEN] Account menu "Manage accounts" opens Settings instead of the Accounts page; the gear menu's sections are ignored  (BE-SHELL-15)
- Where: pages/panels.slint:180 (`manage => { root.open-settings("Accounts"); }`), host/panels.slint:64 (`PanelsState.open-settings(section); Nav.go("settings");`), crates/vx-ui-panels/src/page.rs:418 (`s.on_open_settings(|_| {});`). Settings has no "Accounts" section (vx-ui-shell/src/lib.rs:161-177 list).
- Repro: header account chip -> "Manage" -> lands on Settings (last section). Gear -> "Interface" (or Appearance / Home & startup / Motion & sound) -> Settings opens on whatever section was last shown.
- Expected: Manage -> Accounts page (`Nav.go("accounts")`); gear items -> Settings on that section.
- Fix: host/panels.slint: `manage` -> `Nav.go("accounts")`; in `on_open_settings` set `SettingsState.section` (and `SettingsMoreState` if it owns the section) to the label before/after `Nav.go("settings")`.

### [BROKEN] Windows taskbar progress never shows: the window drops every Progress command  (BE-SHELL-19)
- Where: crates/vx-shell/src/taskbar.rs:1-3,160-170 (Windows/macOS backend calls `WindowOps::set_progress`), crates/vx-shell/src/native.rs:80-82 (sends `WindowCmd::Progress`), crates/vx-ui-shell/src/lib.rs:578 (`WindowCmd::Progress(_, _) => ()`).
- What happens: on Windows (and macOS) downloads/installs never show progress or the red error flash on the taskbar button. Linux uses gdbus and works.
- Fix: implement `WindowCmd::Progress` in vx-ui-shell: on Windows get the HWND via `with_winit_window` + raw-window-handle and drive `ITaskbarList3::SetProgressState/SetProgressValue` (states: normal/indeterminate/error/none); no-op elsewhere. Or drop the feature from the Windows backend so it does not pretend.

### [BROKEN] Instance > Settings: the Java path dropdown only ever offers "Automatic"  (BE-SHELL-25)
- Where: pages/instance_more/settings.slint:218-223,261-266 (options = `root.java-options`), host/instance_more.slint:24,79 (`InstanceMoreState.java-options` default `["Automatic"]`); nothing in Rust sets it: `grep -rn set_java_options crates/vx-ui-*` only hits `InstanceState` (vx-ui-pages/src/instance.rs:125). The helper `vx_ui_instance_more::java_options` (lib.rs:499) is only used by tests.
- Repro: open an instance -> Settings -> Java path -> list shows only "Automatic"; there is no text entry, so a per-instance Java can't be chosen from the UI (an existing custom path shows, but can only be reset).
- Fix: in `load_section("Settings")` also call `list_java` on the worker and `set_java_options(model(java_options(&value)))`; consider a "Browse…" entry using the file picker.

### [BROKEN] Instance > Settings: the Appearance dropdown (Automatic / Dark / Dim) is never saved  (BE-SHELL-26)
- Where: pages/instance_more/settings.slint:128,196-200,255-259 (hard-coded options; not part of `dirty` at :178), crates/vx-ui-instance_more/src/page.rs:607-617 (`_appearance` argument dropped). The Overview tab has a real preset picker (`set_appearance_preset`, vx-ui-pages/src/instance.rs:428-441) that uses the backend preset list.
- Repro: Settings tab -> Appearance -> pick "Dark" -> Save stays dimmed (not dirty); change the name too and save -> appearance is not sent; reopening shows "Automatic".
- Fix: feed this dropdown from `list_appearance_presets` (same ids as the Overview picker), include it in `dirty`, add `appearance_preset` to `settings_patch`, and load the saved value into `appearance-preset`. Or remove the duplicate control.

### [NEEDS FIXING] Toast action buttons are never wired, and notification actions are dropped when toasted  (BE-SHELL-03)
- Where: crates/vx-ui-slint/ui/widgets/toast.slint:28,147 (`Toasts.action(id)`); crates/vx-ui-shell/src/toasts.rs:248 wires only `on_dismiss`; `toast()` (:231) always passes action "" and the intake (:144-164) ignores `item["action"]`.
- What happens: the store's notifications carry an action (vx-ui-panels/src/views.rs:131,352 shows it in the bell panel), but the toast for the same notification has no button. If any caller ever sets an action label, pressing it only closes the card.
- Fix: keep the notification id + action in `Toast`, pass `notification_action_label(&item["action"])` as the label, add `Toasts::on_action` that runs the same route the panel's `notification-activate` uses (vx-ui-panels/src/page.rs), then dismiss.

### [NEEDS FIXING] Ely.by "Cancel" does not cancel the sign-in in flight  (BE-SHELL-04)
- Where: host/accounts.slint:51 `AccountsState.cancel-elyby()` has no Rust handler; vx-ui-accounts/src/page.rs:182-203.
- What happens: Cancel while "busy" closes the dialog, but the request keeps running; `elyby_busy` stays true, so reopening the dialog shows it still busy; if the request later succeeds the account is added anyway after the user cancelled.
- Fix: add `on_cancel_elyby` that bumps a generation counter and clears busy; drop results whose generation is stale.

### [NEEDS FIXING] Broken-instance rows: Repair and Remove are permanently disabled and not wired  (BE-SHELL-05)
- Where: pages/instances.slint:118-127 (`repair-requested`, `remove-requested` are never bound in host/instances.slint:21-41); vx-ui-instances/src/lib.rs:88-95,212-216 (`actionable: false` always).
- What happens: a broken instance folder shows "Needs repair" with two grey buttons that can never be used; the user has no in-app way out.
- Fix: return structured ids from `list_instances` broken entries, bind the two callbacks in InstancesHost to InstancesState callbacks, route to `repair_instance` / trash-delete (with confirm).

### [NEEDS FIXING] "Check now" runs the update check twice  (BE-SHELL-09)
- Where: crates/vx-ui-settings_more/src/page.rs:294-299 (`updates = name == "check_for_updates"`, then `run_action` calls `check_for_updates`) and :30-37 (`load(updates=true)` calls it again).
- Fix: in `run`, when the action is the update check, put its Ok value into `data.updates` instead of calling again.

### [NEEDS FIXING] Settings (more) reloads have no "newest wins": rapid toggles can show an older state, and every toggle re-reads storage usage, audit log and the log tail  (BE-SHELL-10)
- Where: crates/vx-ui-settings_more/src/page.rs:41-73 (each change spawns a thread: set_config, then `SettingsMoreData::load` = 10 calls incl. `get_storage_usage`, `list_audit_log(200)`, `get_log_tail(200)`), applied with no generation check.
- Repro: toggle "Minimize on launch" twice quickly; the first thread's reload can finish last and paint the switch back to the first value while config holds the second. Section switches also reload everything (`on_section_opened`).
- Fix: a generation counter (thread-local Cell, bumped per reload; drop older results in `apply`); after a plain setting change, re-read only `get_config`; keep storage/audit/log for their own sections.

### [NEEDS FIXING] Instance page action replies are not tied to the instance that started them  (BE-SHELL-12)
- Where: crates/vx-ui-pages/src/instance.rs:292-308 (`finish`/`call`: error -> `save_error`, success -> `show_live` of whatever `Nav.instance_id` is now); crates/vx-ui-instance_more/src/page.rs:270-283 (`finish` -> `load_section` of the current instance, `After::Instances` navigates even if the user already left); page.rs:400-470 (`VERIFY` is a single global slot: verifying A then opening B shows A's progress/result line on B's Diagnostics and blocks Verify on B until A ends); play_flow `page_notice` (instance.rs:42-44) writes a launch error for A into B's action line.
- Repro: instance A -> Check for updates (or Join server / Safe mode / Save settings) -> immediately open instance B -> A's error lands on B's page; after a delete of A, the user is yanked to Instances from wherever they went.
- Expected: results for A are shown only while A is open (or as a toast naming A).
- Fix: capture the instance id at click time and compare with `open_instance_id` in `finish` (both crates); key `VERIFY`/`verifying` by instance id; for `After::Instances` only navigate if the route is still `instance` with that id.

### [NEEDS FIXING] Event subscriptions are never removed: per-task watchers leak a bus handler every time  (BE-SHELL-13)
- Where: crates/vx-core/src/events.rs:16-29 (`Subscription` has no `Drop`; only `unsubscribe(self)` removes it). Holders that assume RAII: crates/vx-ui-instance_more/src/page.rs:435-441 (`VERIFY` "dropping it stops the updates" - it does not), crates/vx-ui-pages/src/instance/modpack.rs:384-397 (`Watch { _sub }`), crates/vx-ui-instance_more/src/horizon_controls.rs:393, crates/vx-ui-servers/src/glue.rs:88.
- What happens: each verify / modpack update / Horizon control action adds a permanent `task` handler that runs on every task progress event for the rest of the session. Functionally harmless today (handlers check an id/thread-local), but unbounded, and the comments are wrong. (BE-HZN-09 covers the Horizon page case only.)
- Fix: either `impl Drop for Subscription` (and keep the deliberate long-lived ones in a struct/`std::mem::forget` - play_flow.rs:430 and accounts/home/skin rely on drop-keeps-running) or call `unsubscribe()` where the watch ends (`verify_update`, modpack `on_task_event` end, etc.).

### [NEEDS FIXING] Instance Saves tabs decode every screenshot/world thumbnail on the UI thread (earlier M4, rest)  (BE-SHELL-16)
- Where: crates/vx-ui-instance_more/src/page.rs:52-66 (`more_rows` -> `vx_ui_instance::source_image(&r.thumb, 386)` inside `apply`, on the UI thread); crates/vx-ui-instance/src/thumbnails.rs:112-124 (doc: "built on the calling thread ... UI thread only") -> `imgcache::load_pixels` full decode on a miss.
- What happens: first open of Saves > Screenshots with many 1080p/4K screenshots freezes the window for the sum of their decodes (tens of ms each). Home, Instances, Discover and the Instance overview were fixed (they decode on workers now).
- Fix: decode thumbnails in `load_into`'s worker (`Pictures`-style map of `Pixels`) and only wrap them in `apply`; or apply rows with empty thumbs first and fill them from a worker.

### [NEEDS FIXING] Skin page profile reload has no "newest wins"; quick account switches can show the previous account's skin  (BE-SHELL-17)
- Where: crates/vx-ui-pages/src/skin.rs:189-231 (`load_account` -> `load_profile` -> `spawn_intent`; reply applied with only a FIXTURE check; catalogue `fetch` has a generation, the profile does not). Same on Home: crates/vx-ui-pages/src/home.rs:122-182 (`reload` and `load_player` apply whatever finishes last).
- Fix: bump `generation()` in `load_account` and drop profile replies whose gen is old; on Home keep a thread-local load counter and the account id used for `load_player`.

### [NEEDS FIXING] Idle wake-ups: the Skin figure clock runs at 60 Hz forever, and the frame glue polls maximize state every 100 ms  (BE-SHELL-18)
- Where: crates/vx-ui-pages/src/skin.rs:514-533 (Timer `FRAME` started at attach, only returns early when route != "skin"); crates/vx-ui-pages/src/frame_glue.rs:20-31 (100 ms Repeated timer calling `frame::sync_state`, although vx-ui-shell/src/lib.rs:397-406 already sets `window_maximized` from winit events).
- What happens: the UI thread wakes ~70 times a second even when minimized or hidden. Costs battery/CPU on laptops; contradicts the panels comment "an idle launcher does not wake up".
- Fix: start/stop the Skin timer from the route hook (stop on leave); drop the frame_glue poll (or only run it on platforms where winit misses the event).

### [NEEDS FIXING] Tray "Open", "game ended" and the close prompt don't un-minimize the window; "Open" also un-maximizes it  (BE-SHELL-20)
- Where: crates/vx-shell/src/window_ctl.rs:156-161 (`show()` = `w.show(); w.restore();`), crates/vx-ui-shell/src/lib.rs:547-550,557-563 (`Restore` = `set_maximized(false)`, `Show` = `window().show()` only, `AskClose` = show only).
- Repro (Linux/no tray): Settings > Launcher > Minimize on launch on -> Play -> window minimizes -> quit the game -> `on_game` calls `show()` -> window stays minimized. With a maximized window, tray "Open VortexMC" restores it to normal size. Close-with-server prompt raised from tray Quit-less paths can appear on a minimized window nobody sees.
- Expected: bring the window back in the state it had (maximized stays maximized), un-minimized and focused.
- Fix: make `WindowCmd::Show` do what `single_instance::bring_to_front` does (`set_minimized(false)` + `focus_window()`), and stop calling `restore()` from `WindowController::show` (use a dedicated `Unminimize` command); also un-minimize in `AskClose`.

### [NEEDS FIXING] While the launcher is shutting down (up to ~35 s with games/servers), a second launch is told "ok" and nothing opens  (BE-SHELL-21)
- Where: crates/vx-ui-shell/src/lib.rs:743-748 (listener served until process exit; `on_exit` runs `App::stop` after the loop ends), crates/vx-shell/src/app.rs:438-452 (`stop`: game shutdown wait + `stop_all(STOP_GRACE = 30 s)` + `tasks.shutdown(4 s)`), crates/vx-ui-core/src/single.rs:111-124 (answers "ok" unless `leaving`).
- Repro: host a server, close the launcher ("Stop the server and close"), immediately start it again -> second copy gets "ok" and exits; the first copy's window is already gone (`bring_to_front` upgrade fails silently) -> user sees nothing until they try again later.
- Fix: set `bridge.restarting()` (the `leaving` flag) as soon as a close is accepted / before `on_exit`, so the second copy waits for the port (claim already handles "leaving") instead of exiting.

### [NEEDS FIXING] Removing a user wallpaper and "Restore appearance" run with one click, no confirm  (BE-SHELL-23)
- Where: pages/settings/wallpapers.slint:35 -> crates/vx-ui-settings/src/controller.rs:491-492 (`remove_wallpaper` deletes the launcher's copy, vx-home/src/appearance.rs:~300-306); theme.slint:35 `reset_appearance`.
- What happens: the small remove button on a wallpaper card deletes the imported image file for good; "Reset" wipes accent/blur/glass/theme choices with no undo.
- Fix: route both through a confirm (the settings_more confirm overlay pattern, or a shared ConfirmDialog), or move removed wallpapers to the trash.

### [NEEDS FIXING] `vortexmc://` links are accepted, forwarded to the running copy, and then ignored  (BE-SHELL-24)
- Where: crates/vx-ui-shell/src/lib.rs:318 ("its link is not acted on yet"), single_instance.rs:22 (`move |_link|`), `NativeHost.link` is only used to skip the splash (native.rs:174).
- What happens: a link opens/raises the launcher but does nothing else. Fine if links are not advertised yet; if any page/website/registry entry hands out links, they silently fail.
- Fix (owner decision on which actions to allow): parse an allowlisted set (open instance, open Discover query) and route via `Nav`; otherwise stop registering the scheme.

### [NEEDS FIXING] Instance settings save always resends Java path and JVM args, so an old risky argument asks for confirmation on every unrelated save (earlier M7, rest)  (BE-SHELL-27)
- Where: crates/vx-ui-instance_more/src/lib.rs:434-457 (`settings_patch` always includes `java_path`, `jvm_args`), page.rs:478-512 (`send_settings`, confirm on `confirm_required`).
- Repro: an instance whose saved JVM args include e.g. `-javaagent:` -> rename it in Settings -> "Save these risky changes?" appears although only the name changed.
- Fix: build the patch from fields that differ from the `original-*` values (already in InstanceMoreState).

### [NEEDS FIXING] Crash files have no cap, and nothing tells the user after a crash  (BE-SHELL-28)
- Where: crates/vx-shell/src/crash.rs:9-24 (hook writes `crash-<ms>.txt` for every panic, including ones later caught by `dispatch` (dispatch.rs:100) and the bridge pool (vx-ui-bridge/src/lib.rs:120)); no pruning anywhere.
- Fix: keep the newest N (e.g. 20) when writing; on start, if a crash file newer than the last run exists, show a toast/notification "VortexMC closed unexpectedly - save diagnostics" (earlier review idea 5).

### GOOD
- Panic hook (earlier M8): crates/vx-shell/src/crash.rs logs every panic with a redacted backtrace and writes logs/crash-<ms>.txt; installed in main.rs before the window; diagnostics picks the files up (vx-health/src/diagnostics.rs:286).
- Single-instance (earlier H1): listener is served (vx-ui-shell/src/lib.rs:743-745, single_instance.rs), second launch un-minimizes and focuses the window; restart handshake ('leaving') set before restart_app runs (vx-ui-bridge/src/lib.rs:168-176, earlier L4 fixed).
- Window position (earlier L5) saved on move and restored only when a monitor still holds the title strip (vx-ui-shell/src/position.rs); size/maximize bookkeeping and one debounce worker thread (earlier L9 fixed, vx-shell/src/window_state.rs:37-41).
- Every exported-global Slint callback (162 across 14 globals) and every AppWindow callback has a Rust handler except the three listed above (HomeState.next-wallpaper, AccountsState.cancel-elyby, Toasts.action); component callbacks not bound by a host: only Instances broken-row repair/remove (BE-SHELL-05).
- Bridge: calls run on a 4-worker pool with overflow threads, panics caught, whole-number normalisation; dispatch catches handler panics (vx-shell/src/dispatch.rs:100).
- Stale replies fixed where the earlier review flagged them: Instance overview + health (OVERVIEW_LOAD generation, instance.rs:24-27,224-243), Saves/Diagnostics/Settings tabs (LOAD, instance_more/page.rs:18-21,169), modpack info (modpack.rs:162), Discover search gate + installed listing check (controller.rs:477-520).
- UI-thread decoding moved to workers for Home (vx-ui-home decode_images), Instances (decode_covers), Discover icons (fetch_missing_icons, http(s) only: earlier L7 fixed) and the Instance overview (Pictures); wallpaper decode on 'vx-wallpaper' thread with a generation counter.
- Play flow (earlier H3/M9): one shared play_flow store, 'Launching…' immediately, game-event driven state on all pages, launch_blocked dialog with Fix it / Launch anyway (vx-ui-pages/src/play_flow.rs).
- Risky JVM/Java confirm (earlier M7): confirm_required now shows the risk text and resends with confirmed=true only on Confirm (instance.rs:466-488, instance_more/page.rs:490-512).
- Destructive confirms (earlier M10): delete instance, world, screenshot, backup, restore backup, mod/pack remove, account remove, clear caches/tokens/audit log all ask first.
- Discover duplicate instance names (earlier M6): unique menu labels mapped to ids (controller.rs:54-79).
- Settings memory field (earlier L2) validates instead of silently saving 4096; appearance preset list on the Overview (earlier L3) reads the right shape.
- Header tab order: built from ui.tabs_order/tabs_hidden with Home always visible and My servers pinned last (vx-ui-settings/src/header_tabs.rs); route slot drives the page-slide direction.
- Close prompt for hosted/Horizon servers: shown only for user closes (not Quit), stop runs off the UI thread (native.rs:248-266); Keep running only offered for Horizon (hosted servers die with the launcher, text says so).
- Toast queue: max 3 visible, FIFO waiting, ids wrap safely, intake toasts only notifications newer than window start (vx-ui-shell/src/toasts.rs, tested).
- Discord IPC timeouts (earlier L8) bounded by deadline + frame count (vx-discord).
- Header feed: download ring from running download tasks, pulse on finish, bell wiggle only on a real unread increase (header_feed.rs).

## Earlier review status (/mnt/project-files/reviews/06, shell/UI parts)
- H1 single-instance listener never served: **fixed** (vx-ui-shell/src/lib.rs:743-745).
- H2 Ignore warning sends empty reason: **fixed** (DEFAULT_IGNORE_REASON, vx-ui-instance_more/src/lib.rs:378-390). Severity/launch-gate side is BE-HEALTH-02.
- H3 no "launch anyway": **fixed** (play_flow dialog).
- M4 image decode on UI thread: **mostly fixed** (Home, Instances, Discover, Instance overview); **still present** for Saves thumbnails -> BE-SHELL-16. Cover fallback to unlimited `load_from_path`: fixed (cover.rs refuses over-limit, test at cover.rs:181).
- M5 instance page stale load: **fixed** for loads; action replies still untied -> BE-SHELL-12.
- M6 Discover by display name: **fixed**.
- M7 risky Java/JVM auto-confirmed: **fixed**; residue (unchanged fields resent) -> BE-SHELL-27.
- M8 no panic hook: **fixed**; follow-up BE-SHELL-28.
- M9 Home launch state: **fixed** (play_flow).
- M10 destructive one-click actions: **fixed** for instance/backup/screenshot/world; new ones found: BE-SHELL-06, BE-SHELL-23 (BE-CONTENT-10 / BE-SRV-07 cover servers/add-ons).
- L2 memory parse fallback: **fixed**. L3 presets dropdown: **fixed** (Overview); the Settings-tab Appearance dropdown is a separate dead control -> BE-SHELL-26.
- L4 restart flag ordering: **fixed**. L5 window position: **fixed**. L7 Discover non-http icons: **fixed**. L8 Discord IPC: **fixed**. L9 thread per resize: **fixed**.
- (M1-M3, L1, L6, L10 are health/content backend items, covered by BE-HEALTH / BE-CONTENT.)

## Not re-reported (already in other reports)
BE-SHELL-10 in the Horizon report (horizon status on the UI thread at close), BE-GAME-01 (closing kills games; relevant to BE-SHELL-01), BE-HZN-09 (Horizon subscriptions), BE-CONTENT-02 (unused bridge methods), BE-CONTENT-10 (server remove), BE-HEALTH-06 (screenshot View).
