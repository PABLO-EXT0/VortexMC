# BE-HEALTH review: vx-health, vx-import, worlds, backups, world transfer, world trash

Static code review of the current tree (PR 39 tip). I ran no cargo commands and made no repo changes. I traced UI callbacks through the bridge to the backend wherever this area has UI.

**Summary: CRUCIAL 3 · BROKEN 3 · NEEDS FIXING 13 · GOOD 22**

## Findings

### [CRUCIAL] Deleted worlds and instances cannot be restored from the UI, but the app says they can  (BE-HEALTH-01)
- Where:
  - Delete world: `crates/vx-ui-instance_more/src/page.rs:351-361`. The confirm text says "The world is moved to the trash."
  - Backend: `crates/vx-content/src/removal.rs:130-146` puts the world in the **world trash**.
  - The world trash methods `list_world_trash`, `restore_world_trash`, `purge_world_trash` and `empty_world_trash` (`crates/vx-content/src/bridge.rs:526-570`) are called nowhere in `vx-ui-*`.
  - Settings > Storage > "Open trash": `crates/vx-ui-settings_more/src/lib.rs:323-324` calls `list_trash`. `page.rs:276-280` (`run`) throws the result away, so the click shows nothing.
  - Notifications: `crates/vx-content/src/world_trash.rs:561-563,587-590` say "Restore it from Trash > Worlds" and "Open Trash > Worlds". That screen does not exist.
- What happens / repro: Instance > Worlds > menu > Delete > confirm. The world leaves the list. The user has no way to see or restore it. When retention runs out, `tick()` deletes it permanently (`world_trash.rs:541-556`). A day before that, a notification points to a screen that isn't there. Deleted instances (the general trash) have the same problem.
- Expected: a Trash view (instances + worlds) with Restore, Delete for good, and Empty. Or, until that exists, the delete text must stop promising a trash the user can open.
- Suggested fix: add a trash panel (Settings > Storage, or a panel) built on `list_trash`/`restore_trash`/`purge_trash` and `list_world_trash`/`restore_world_trash` (with the `ask`/`rename`/`replace` conflict flow). Make "Open trash" open it. This is an owner call because it is new UI and a design decision. Data-loss risk.
- Evidence: `grep -rn "world_trash" crates/vx-ui-*` finds nothing.

### [CRUCIAL] One click on "Ignore warning" for a red finding switches off the launch gate for it for good  (BE-HEALTH-02)
- Where: `crates/vx-ui-instance_more/src/page.rs:581-589` (no confirm, reason `""`). `lib.rs:372-389` swaps in `DEFAULT_IGNORE_REASON`. `crates/vx-health/src/engine.rs:42-46` (`ignore_hides`: a red ignore hides red) and `:485-498` (`gate` counts only `shown`).
- What happens: earlier H2 is fixed, so Ignore now works, but it works in one click and for every severity. A red finding (for example duplicate mod ids, or `java_mod`) disappears from the badge and **never blocks a launch again** while its id stays the same. The user is never asked and never sees what ignoring a red means.
- Expected: owner decision. Options: (a) only amber and blue can be ignored; (b) red needs a confirm dialog that explains the launch gate; (c) ignored reds still show in the launch-blocked dialog, marked "ignored".
- Suggested fix: in `page.rs` `on_ignore_warning`, look up the row's severity (the Diagnostics rows would need to carry it, see BE-HEALTH-09) and open `confirm::ask` for red. Optionally have `gate()` count ignored reds.
- Evidence: `engine.rs` test `an_ignored_red_stays_hidden_while_red` confirms this is the intended engine behaviour.

### [CRUCIAL] Import from other launchers, instance-zip import, world transfer, and config reset/restore have complete backends but no UI  (BE-HEALTH-03)
- Where:
  - `crates/vx-import/src/bridge.rs:15-24` registers 8 methods (`list_import_sources`, `review_source_import`, `install_source_import`, `pick_instance_zip`, `review_instance_import`, `install_instance_import`, and others).
  - `crates/vx-content/src/bridge.rs:434-518` has `plan_world_transfer`, `start_world_transfer` and `undo_world_transfer`.
  - `crates/vx-health/src/services.rs:24-26` has `reinstall_loader`, `reset_instance_config` and `restore_instance_config`.
  - None of these names is called in any `vx-ui-*` crate or `.slint` file. The only "Import" in the UI is "Import a theme".
- What happens: these features can't be reached. That includes the review screens, the programs and risky-args confirmations, and move vs copy.
- Expected: owner decides whether these ship in this release and where they go (Instances header "Import", world card menu "Copy/Move to…", Diagnostics "Reset config").
- Suggested fix: new pages or dialogs. The backend contracts are ready: `review` returns `programs`, `args`, `problems` and `needs`; `install_*` takes the `confirmed`, `accept_programs`, `use_args`, `use_java`, `move` and `identify` flags. The UI must show the risk lists before it sends the flags.

### [BROKEN] Restoring an instance backup while that instance is busy or running leaves an empty "X (restored)" instance behind  (BE-HEALTH-04)
- Where: `crates/vx-content/src/bridge.rs:418-425`. `crates/vx-content/src/backups.rs:375-400` (`prepare_restore` calls `instances.create(...)`).
- What happens / repro: start the game for instance A, or start any task on it (a backup, for example). Then go to Backups > Restore on an instance backup. `prepare_restore` creates the new instance first. After that, `try_start_instance(iid, …, Some(&game), …)` refuses with "Stop the game first" or instance_busy. Nothing deletes `plan.new_id`, so an empty "A (restored)" stays in the instance list. `run_restore`'s cleanup (`backups.rs:449-451`) never runs, because the task never started.
- Expected: no new instance unless the restore actually starts.
- Suggested fix: in the bridge, `match try_start_instance(..) { Err(e) => { if !new_id.is_empty() { let _ = st.launch.instances.delete(&new_id); } return Err(e) } }`. Or move `instances.create` into the task body.

### [BROKEN] "Create backup" and the world "Back up" button give no result: the list reloads before the backup exists  (BE-HEALTH-05)
- Where: `crates/vx-ui-instance_more/src/page.rs:305-308` (`After::Reload("Backups")` right after `backup_instance` returns a *task*), `:317-320` (world "Back up", `After::Nothing`), `:330-338` (Restore, `After::Nothing`).
- What happens / repro: Backups > Create backup. The bridge call returns as soon as the task starts, and `finish` reloads `list_backups` at once. The zip is still being written, so the list doesn't change and the click looks dead. Worlds > Back up shows nothing, and you have to leave the tab and come back to see the backup. After Restore, the Worlds list doesn't show "Name (restored)" either.
- Expected: progress on the button or row, then a reload when the task ends.
- Suggested fix: reuse the existing `verify_started` / `VERIFY` task-subscription pattern (`page.rs:410-470`). Subscribe to `task` events for the returned id, show progress in `save_error`/a status line, and run `load_section` when the state is `done`. For an instance restore, also show "Restored as a new instance: <name>" (the bridge returns `new_instance_id`).

### [BROKEN] Screenshot card primary button "View" does nothing  (BE-HEALTH-06) *(outside my area, found while tracing; pass to the UI reviewer)*
- Where: `crates/vx-ui-slint/ui/pages/instance_more/saves.slint:25` (`action-label` "View" for Screenshots), `:178` sends `row-action`. `crates/vx-ui-instance_more/src/page.rs:313-341` `row_action` has no `"Screenshots"` arm (`_ => {}`).
- Suggested fix: add a `"Screenshots"` arm that opens the screenshot viewer, or `open_path` the file. Otherwise hide the button.

### [NEEDS FIXING] Restore confirm text says the current world is replaced and lost. It isn't.  (BE-HEALTH-07)
- Where: `crates/vx-ui-instance_more/src/page.rs:330-333`: "Your current world will be replaced with this backup. Anything played since then will be lost."
- What happens: the backend never overwrites. A world comes back as `"<name> (restored)"` (`backups.rs:333-345`), and an instance backup becomes a **new** instance (`backups.rs:375-400`). The warning puts users off a safe action and gives them the wrong idea of where the restored copy will appear.
- Suggested fix: "This backup comes back as a new copy named "<name> (restored)". Your current world is not changed." Use different wording for instance backups ("…as a new instance").

### [NEEDS FIXING] The automatic backup when a game closes doesn't take the instance busy lock  (BE-HEALTH-08)
- Where: `crates/vx-content/src/auto_backup.rs:207-214` (`ctx.tasks.start(...)`, not `try_start_instance`). `Backups::require_stopped` checks once per world (`backups.rs:198-204`).
- What happens / repro: close the game, which starts the auto backup, then press Play again straight away. `launch_with`'s `guard_instance` (`vx-game/src/launch/launcher.rs:264`) doesn't see the auto-backup task, so the game starts and writes region files while they are being zipped. The backup is inconsistent but still marked successful. It can also overlap a manual restore or transfer on the same instance. This is what is left of earlier 04-M2.
- Suggested fix: start it with `try_start_instance(iid, name, TASK_NAME, true, None, …)`. The task already waits for the game to stop, so the game check should stay inside `run()`.

### [NEEDS FIXING] The Diagnostics list shows no severity, offers "Open content" for every finding, and has no Fix buttons  (BE-HEALTH-09)
- Where: `crates/vx-ui-instance_more/src/lib.rs:157-190` (the Row drops `severity`, `fixes` and `mods_involved`). `crates/vx-ui-slint/ui/pages/instance_more/diagnostics.slint:150-166`.
- What happens: red, amber and blue findings all look the same. "Open content" just goes to the Content tab (`page.rs:601-605`), even for findings like `java_32bit`, `ram_low` or `jvm_invalid` that have nothing to do with a mod. The one-click fixes (`fix_health_issue`, which already has a wrapper at `vx-ui-core/src/play.rs:292`) only appear in the launch-blocked dialog.
- Suggested fix: carry `severity` into the row (badge or colour). Show "Open content" only when `mods_involved` is not empty. Add a "Fix" button for `fixes[0]` when its type isn't `find`, using `play::apply_fix`.

### [NEEDS FIXING] The "Check history" tab is always empty  (BE-HEALTH-10)
- Where: `diagnostics.slint:119,133-136`. No backend keeps check history: `engine.rs` stores only the latest `summary`.
- Suggested fix: remove the tab, or record the last N summaries in the health state file (`engine.rs` `check()` already writes `state["summary"]`; add a capped `history` array) and fill the tab from it.

### [NEEDS FIXING] World transfer only checks the target instances at the start; they aren't locked while the transfer runs  (BE-HEALTH-11)
- Where: `crates/vx-content/src/bridge.rs:474-481` (`guard_op(target, moving, || Ok(()))` is a one-time check). The task holds only the source id. `undo_world_transfer` (`:505-518`) uses `tasks.start` and holds nothing (`world_transfer.rs:470-479` checks once).
- What happens: a target instance can be launched, or have mods updated, while worlds are copied or renamed into its `saves/`. With `conflict=replace`, `one()` re-checks only `session_locked` (`world_transfer.rs:376-379`). That works now on Windows too, but the game may not have opened the world yet.
- Suggested fix: let a task hold more than one instance (a `try_start_instances(&[ids])` in `vx-core/src/tasks.rs`), and use it for transfer and undo.

### [NEEDS FIXING] Stale ignore records pile up toward the 200 cap, and the user can't see them  (BE-HEALTH-12)
- Where: `crates/vx-health/src/engine.rs:27,584-588`. Ids include the mod paths (`base.rs` finding id), so an updated jar gets a new id. The old record stays in `state["ignored"]`, but the Ignored tab lists only findings that still match (`engine.rs:369-379`).
- What happens: after enough mod updates, "Too many ignored warnings. Un-ignore some first." appears, and there is nothing left in the UI to un-ignore.
- Suggested fix: in `check()`, drop ignore records whose id hasn't matched a finding for 30 days (add a `last_seen` field), or count only the matching ones toward the cap.

### [NEEDS FIXING] Config reset/restore and the quick health fixes don't take the busy lock  (BE-HEALTH-13)
- Where: `crates/vx-health/src/services.rs:122-135` (`reset_instance_config`, `restore_instance_config` run outside `guard_op`). `crates/vx-health/src/fixes.rs:88-114`: `disable`, `enable`, `remove`, `clear_java`, `set_memory` and `remove_jvm_args` check only `is_active`.
- What happens: these can run while a mod update, loader switch or repair task is working on the same instance, for example by clicking a fix in the launch-blocked dialog while an update runs. That causes racing renames in `mods/` or `config/`.
- Suggested fix: wrap the sync bodies in `TaskManager::guard_instance(id, name, Some(&is_active), || …)`, the same way `vx-content` `guard_op` does.

### [NEEDS FIXING] Import still drops exact credential *names* and key extensions at any depth  (BE-HEALTH-14)
- Where: `crates/vx-import/src/tree.rs:79-97`. `is_credential_name` (exact names `session.json`, `accounts.json`, `tokens.json`, `clientid.txt`, and `*.key`, `*.pem`, `*.p12`, `*.pfx`) is applied to every file under `saves/`, `mods/` and `config/`. The test at `:583` expects `saves/W/tokens.json` to be skipped.
- What happens: a mod's data file or a datapack file with one of these names (for example `config/<mod>/accounts.json`, or `saves/W/data/session.json` from a mod) is left out. The user sees only a count. Earlier 04-M4 is mostly fixed: substring hints now apply only to root and `config/` files.
- Suggested fix: apply the exact-name rule only at the source root, plus the known launcher folders. List the skipped relative paths in the review (`Walk.secrets` is only a counter now).

### [NEEDS FIXING] A "move" import can fail at the check step on read-only files  (BE-HEALTH-15)
- Where: `crates/vx-import/src/run.rs:107-112` (`verify_copies` opens each copy with `.write(true)` so it can `sync_all`), and `run.rs:285-300` (`move_tree` uses `fs::copy`, which keeps read-only permissions when the stage is on another disk).
- What happens: if a source file was read-only and the stage→instance rename had to fall back to copying, the check fails with "Could not check the copy". The whole import is undone and the new instance deleted. The source is safe.
- Suggested fix: open read-only on Unix (`File::open` and `sync_all` work on a read-only fd). On Windows, clear the read-only attribute on the copy first.

### [NEEDS FIXING] World backups of Horizon instances: manual and automatic backups disagree  (BE-HEALTH-16)
- Where: `crates/vx-content/src/auto_backup.rs:193-201` skips Horizon and says "as manual backups of them are refused too". But `backups.rs:288-302` (`create_world`) accepts Horizon worlds. Only `create_instance` refuses them (`:306-311`).
- Suggested fix: decide one way. Either allow auto backups for Horizon worlds, or refuse `create_world` for Horizon and hide "Back up" on those cards. Then fix the comment.

### [NEEDS FIXING] A backup zip can be left with no note  (BE-HEALTH-17)
- Where: `crates/vx-content/src/backups.rs:262-268`. The `.zip` is moved into place before `write_json` writes the `.json` note.
- What happens: if writing the note fails (disk full right at the end), the error is reported, but `<id>.zip` stays in `backups/<iid>/`. It's invisible in the list (`list` needs the note) and still counts toward disk use.
- Suggested fix: write the note to a temp name first, or `remove_file` the zip when `write_json` fails.

### [NEEDS FIXING] World-trash restore with "replace" doesn't put back the world it replaced when the restore fails  (BE-HEALTH-18)
- Where: `crates/vx-content/src/world_trash.rs:396-406` (`put(existing)`, lock dropped, then `restore_into`).
- What happens: if `restore_into` fails (for example a copy error across disks), the replaced world is now also in the trash, the restored one didn't arrive, and the error doesn't mention it. Nothing is lost, but the user is confused. Not reachable from the UI today (see BE-HEALTH-01).
- Suggested fix: if `restore_into` returns Err, `restore(&json!(replaced), &target, "ask")`, the same way `world_transfer::one` uses `put_back`.

### [NEEDS FIXING] A cross-disk world move whose source can't be trashed is reported as failed, and its copy can't be undone  (BE-HEALTH-19)
- Where: `crates/vx-content/src/world_transfer.rs:416-424`.
- What happens: the copy into the target succeeds, then `trash.put(source)` fails. The world now exists in both places, the row is listed under `failed`, and the op isn't added to `ops`, so Undo doesn't know about the copy.
- Suggested fix: on that failure, record the op as `kind: "copy"` with a `source_kept` warning and push it to `ops`.

### [NEEDS FIXING] Pre-release parts are compared as plain strings in version ranges  (BE-HEALTH-20)
- Where: `crates/vx-health/src/ranges.rs:83-86` (`a.1.cmp(&b.1)` on `Vec<String>`).
- What happens: "pre10" sorts before "pre2", and "rc1" sorts after "beta3" by luck only. Range checks against pre-release mod or loader versions can give a wrong answer, and a wrong `Some(false)` becomes a red `java_mod` or dependency finding. The module's own rule is that unsure cases should be `None`.
- Suggested fix: compare semver-style, part by part (numeric parts by value, numeric before alphanumeric), or return `None` when both sides are pre-releases.

## GOOD
- Config backup restore never prunes the archive being restored (`vx-game/src/config_backup.rs:52-92,158`). There is a regression test.
- `Backups::walk` and `write` fail on any unreadable file or folder. Only `session.lock` and links are skipped (`backups.rs:43-90,233-239`).
- Backup restore across disks stages in `saves/.vortex-transfer-*`, then renames, and cleans up on error (`backups.rs:418-431`).
- Zip extraction enforces each entry's declared size, plus a per-archive budget (`vx-core/src/security.rs:495-521`).
- `session_locked` uses `F_GETLK` on Unix and `try_lock` on Windows (`world_facts.rs:283-330`).
- The busy lock covers backup, restore, transfer source, delete world, world-trash restore, repair, reinstall loader and verify. `launch_with` refuses while a task holds the instance (`launcher.rs:264`).
- A "move" import refuses when a world is open, checks again before deleting, re-hashes and fsyncs every copy before any source file is removed, and deletes only files whose size and mtime haven't changed (`vx-import/src/run.rs`).
- Import tree walk: `O_NOFOLLOW|O_NONBLOCK`, re-check at copy time, `create_new` destinations, depth and size caps (`tree.rs`).
- Substring credential hints are limited to root and `config/` files and never apply to folders (`tree.rs:39-97`). There are tests.
- Zip import re-checks that the archive still matches the review (names and sizes) before unpacking (`zipimport.rs:478-490`).
- Source import requires `confirmed`, `accept_programs` when programs are present, a free-space check, and a validated Java path; it audits risky args (`importers.rs:511-690`).
- Transfer undo marks each step, so a retry after a partial failure works (`world_transfer.rs:486-541`).
- `existing_name` errors instead of panicking (`world_trash.rs:397`, `world_transfer.rs:371`).
- World-trash `recover()` holds the lock, so it can't delete an in-progress `world.part` (`world_trash.rs:637-662`).
- An ignore records its severity, and amber→red brings the finding back (`engine.rs:42-46`).
- The UI's Ignore sends a default reason, so it now works (`vx-ui-instance_more/src/lib.rs:372-389`).
- The launch-blocked dialog with "Launch anyway" and fix buttons exists (`vx-ui-core/src/play.rs:228-245`, `vx-ui-pages/src/play_flow.rs:279`).
- `Fixes::remove` is all-or-nothing and rolls back on error (`fixes.rs:233-250`).
- Safe-mode restore keeps unresolved pairs in the record (`safe_mode.rs:83-117`).
- Risky Java and JVM args on the instance Settings tab go through `confirm_required` and a dialog (`page.rs:494-512`).
- Delete world, delete screenshot, delete backup and delete instance all ask for confirmation first (`page.rs:351-387,625-639`).
- Diagnostics loads use a newest-wins `LOAD` generation, and the "Not checked yet" vs "All good" summary is correct (`page.rs:131-141`, `lib.rs:197-209`).

## Earlier review status
| Earlier finding | Status |
|---|---|
| 04-H1 ping pong length allocation | Fixed (`server_ping.rs:124,560`, `PONG_LEN` check plus test) |
| 04-M1 `session_locked` false on Windows | Fixed (`world_facts.rs:310-329`) |
| 04-M2 no busy lock for backup/transfer/restore vs Play | Mostly fixed (busy lock). Still present for the auto backup (BE-HEALTH-08) and transfer targets/undo (BE-HEALTH-11) |
| 04-M3 backups skip unreadable files | Fixed |
| 04-M4 import drops "secret"/"token" names | Mostly fixed. Exact names and extensions are still dropped at depth (BE-HEALTH-14) |
| 04-M5 "move" import while a world is open / no fsync | Fixed |
| 04-M6 zip member limited to global cap only | Fixed (declared-size check in `extract_member`) |
| 04-L1..L5, L10, L12 (servers.dat, ping, MOTD, home_servers, SRV, textconfig) | Not re-checked (servers area), apart from H1 |
| 04-L6 world-trash `recover()` without lock | Fixed |
| 04-L7 partial cross-disk world restore | Fixed |
| 04-L8 transfer undo not retryable | Fixed |
| 04-L9 `unwrap()` panics in replace | Fixed |
| 04-L11 instance_media cover/world count | Fixed (`image_facts`, level.dat + no-dot rule) |
| 06-H2 Ignore always fails (empty reason) | Fixed. Now raises BE-HEALTH-02 (one-click ignore of red) |
| 06-H3 no "launch anyway" for `launch_blocked` | Fixed (play.rs / play_flow.rs) |
| 06-M1 config restore deletes its own backup | Fixed |
| 06-M2 ignore keyed without severity | Partly fixed: amber→red resurfaces. An ignored red still bypasses the gate (BE-HEALTH-02) |
| 06-M3 repair/reinstall/verify not locked | Fixed for task-based jobs. Sync config/fix ops still aren't locked (BE-HEALTH-13) |
| 06-M10 destructive actions without confirm (backup/world/instance delete) | Fixed (confirm dialogs) |
| 06-L1 `Fixes::remove` not all-or-nothing | Fixed |
| 06-L10 safe-mode orphaned `.safemode` files | Fixed |
