# vx-content (content, mods, packs, modpacks, servers, screenshots, covers, bridge) review

Reviewer: BE-CONTENT. This was a static code review only. I did not run cargo or the app. Paths are relative to `crates/`.

**Summary: CRUCIAL 3 · BROKEN 7 · NEEDS FIXING 7 · GOOD 22**

Bridge cross-check method: I collected every method that `vx-content/src/bridge.rs`, `content/bridge.rs` and `modpack/bridge.rs` register (125 methods) and grepped every UI and shell crate for the quoted name. In the other direction, I matched every `call`/`spawn`/intent method string in `vx-ui-*` and `vx-shell` against all methods registered in the repo. No UI call targets a missing method. The only unmatched names are a dynamic `method` variable in `vx-ui-servers-page/src/page/detail.rs:90`, which is fine, and the `"nosuch"` fixture in a unit test. Going the other way, 38 registered methods have no UI caller (see BE-CONTENT-02).

## Findings

### [CRUCIAL] Packs that need a review can't be installed anywhere, and the error points to a page that doesn't exist  (BE-CONTENT-01)
- **Where:** `vx-ui-discover/src/bridge.rs:209-217` and `:85-87`. The backend side is `modpack/bridge.rs:75` (`pick_modpack_file`) and the `accept_skipped`/`accept_programs` options of `install_modpack`.
- **What happens / repro:** Discover → Modpacks → Install on a pack that has files that can't be downloaded automatically (common on CurseForge) or that ships scripts/executables. The UI discards the download and shows "This modpack ships files or programs that need a review. Install it from the Modpacks page." The native UI has no Modpacks page. No UI ever sends `accept_skipped=true` or `accept_programs=true`. `pick_modpack_file` (importing a local .mrpack/.zip) has no caller either. Result: these packs and local pack files can't be installed at all.
- **Expected:** A review dialog listing the skipped files and programs, with explicit opt-ins, plus an "Import modpack file" entry.
- **Suggested fix:** Add a modpack review dialog (Discover, or an Instances "Import" action). It would call `review_modpack` and show `skipped` and `programs`, then call `install_modpack` with the person's explicit `accept_*` choices. Wire `pick_modpack_file` to an Import button. Until then, change the message so it doesn't name a page that doesn't exist. This is the owner's call: it decides how users confirm running programs a pack ships, which is a security UX decision.
- **Evidence:** `message: "This modpack ships files or programs that need a review. Install it from the Modpacks page."`. `grep -rn "Modpacks page\|pick_modpack_file" vx-ui-*` finds only this string.

### [CRUCIAL] 38 bridge methods have no UI caller  (BE-CONTENT-02)
- **Where:** registered in `vx-content/src/bridge.rs`, `content/bridge.rs` and `modpack/bridge.rs`. No caller in any `vx-ui-*`, `vx-shell` or `vx-ui-shell` source.
- **What happens:** These backend features can't be reached from the native app:
  - Mods: `undo_mod_change`, `find_duplicate_mods` (only `keep_newest_mods` is reachable, from a notification), and "Update all" (`update_mods`; the `InstanceIntent::UpdateMods` intent is never built).
  - Resource packs and shaders: `check_pack_updates`, `update_packs`, `switch_pack_version`, `reorder_packs`, `undo_pack_change`, `pack_thumbnail`, `add_pack_dropped` (drag-and-drop), `save_shader_preset`, `apply_shader_preset`, `restore_shader_preset`, `delete_shader_preset`, `shader_engine_offer`, `install_shader_engine`.
  - Data packs: `list_datapacks`, `remove_datapack`, `list_instance_worlds`.
  - Modpacks: `pick_modpack_file`, `preview_modpack_export`.
  - Worlds: `world_delete_info`, `plan_world_transfer`, `start_world_transfer`, `undo_world_transfer`, `list_world_trash`, `restore_world_trash`, `purge_world_trash`, `empty_world_trash`.
  - Screenshots: `delete_screenshots` (bulk), `export_screenshots`, `screenshots_signature`, `put_screenshot_thumb`.
  - Icons and covers: `set_instance_icon`, `set_instance_cover` (the UI uses `pick_instance_cover` from `vx-shell/src/home.rs` instead).
  - Servers and notifications: `list_home_servers`, `add_home_server`, `remove_home_server`, `ping_home_servers`, `clear_notifications`.
- **Expected:** Every shipped backend method is either surfaced or removed.
- **Suggested fix:** The owner decides which features ship in this release. Some of these I'd call contained wiring jobs (see BE-CONTENT-06 and BE-CONTENT-09). For the rest: either add UI, or move them behind a `#[cfg]` or delete them so their attack surface and maintenance cost go away.
- **Evidence:** the grep script output, kept in reviewer scratch at `/tmp/bescr/x.py`. Each name above returns only `vx-content/src/...` (and tests).

### [CRUCIAL] Discover refuses resource packs and shaders for Horizon instances, but the instance page lists and manages them  (BE-CONTENT-03)
- **Where:** `vx-content/src/content/facade.rs:333-335` (`target`). The instance page calls `packs_view` for Horizon instances too (`vx-ui-instance/src/lib.rs:288`).
- **What happens:** Picking a Horizon instance in Discover and installing any resource pack or shader fails with "Horizon instances do not use Modrinth or CurseForge content…". The message talks about mods, yet the check blocks every kind. The Resource packs and Shaders tabs on a Horizon instance work with local files.
- **Expected:** Either packs install, or the message and the filter say clearly that packs are unsupported.
- **Suggested fix:** If Horizon accepts vanilla resource packs, limit the check to `kind == "mod"`. This is the owner's call on product scope.

### [BROKEN] "Export pack" always fails with "options must be an object"  (BE-CONTENT-04)
- **Where:** `vx-ui-instance/src/lib.rs:240-242` sends `("export_modpack", [instance_id, Value::Null])`. `vx-content/src/modpack/bridge.rs:36-37` runs `export_options(a.get(1))`, which calls `require_dict(options)` and rejects null.
- **What happens / repro:** Instance → Content → "Export pack". The page shows the save error "options must be an object". Nothing is exported. The unit test `export_and_prepare_intents_match_the_ledger_arguments` asserts the null argument, so it locks the bug in.
- **Expected:** An .mrpack is written to the exports folder, and the UI says where.
- **Suggested fix:** In `export_options`, treat null as `{}`, the way `bridge.rs::options()` already does: `let o = require_dict(if options.is_null() { &json!({}) } else { options }, "options")?;`. Also follow the returned task in `vx-ui-pages/src/instance.rs`, which today runs `finish` with `reload=false` and ignores the task, and show "Saved to …" with a reveal action.

### [BROKEN] Changing a mod's version never finishes in the UI: the page stays "switching" and the buttons stay disabled  (BE-CONTENT-05)
- **Where:** `vx-ui-pages/src/instance/versions.rs:264`: `if task["finished"].as_bool() == Some(true)`. `vx-core/src/tasks.rs:25,171` defines `finished: Option<f64>`, a timestamp or null and never a bool.
- **What happens / repro:** Instance → a Modrinth/CF mod → Change version → pick a build. `operation-state` is set to "switching" (line 205), and the watcher thread polls `list_tasks` every 400 ms forever. It stops only when the task is pruned (after 20 other tasks finish), and that exit `break`s without calling `switch_finished`. So "Export pack", "Add mods" and "Check for updates" (all `disabled: operation-state != ""`, `content.slint:92-93,114`) stay disabled until restart. The mod list is not reloaded, and a failed switch shows no error.
- **Expected:** When the task ends, the state resets, the list reloads, and errors show.
- **Suggested fix:** Use `task["finished"].is_number()`, or check `state` in done/error/cancelled. Also call `switch_finished(ui, b, "error", "…")` on the `break` paths (task missing, or `list_tasks` failing). Better still, use the shared `more::task_ended`/`watch` helper that `modpack.rs` uses.

### [BROKEN] "Check for updates" on non-Horizon instances shows nothing, and there's no way to update mods  (BE-CONTENT-06)
- **Where:** `vx-ui-pages/src/instance.rs:375-388` (perform `CheckUpdates`, `reload=true`) and `:294-300` (`finish` ignores `Ok(value)`). `InstanceIntent::UpdateMods` is never built (`vx-ui-instance/src/lib.rs:119`).
- **What happens:** `check_mod_updates` runs synchronously (network), and the button never shows "Checking…" because `operation-state` is never set for this path. The `{updates, failed}` result is thrown away, and the page just reloads. No row shows "update available", and no "Update all" button exists.
- **Expected:** The button shows a busy state, then a list or count of updates with "Update all" or per-mod update. After that, follow the `update_mods` task.
- **Suggested fix:** Handle the result in a dedicated function: set `operation-state="checking"`, store the updates in the view model, and render a badge plus an "Update N mods" button. That button sends the `UpdateMods` intent and follows the task like `modpack.rs::watch`.

### [BROKEN] Discover marks content "Installed" as soon as the install task starts  (BE-CONTENT-07)
- **Where:** `vx-ui-discover/src/bridge.rs:189-191` returns the `install_content` result, which is only the task start. `vx-ui-discover/src/controller.rs:654-668` → `view_model.rs:157-166` sets `item.installed = true`.
- **What happens / repro:** Install a mod with the network blocked, or while the game starts. The card flips to "Installed" right away. The task then fails ("Stop the game first", a download error, a hash mismatch), and the card still says Installed. The error never shows on Discover. The modpack path waits with `wait_task` and is correct.
- **Expected:** The card stays "Installing…" until the task finishes, and a failure shows on the card.
- **Suggested fix:** In `install_hit`, after `install_content`, call `wait_task(b, &task, "The install did not finish.")`, as `install_modpack` does.

### [BROKEN] Installs whose plan has warnings always fail, with no confirm step  (BE-CONTENT-08)
- **Where:** `vx-ui-discover/src/bridge.rs:180-191` sends `install_content` with `force=false` whenever `plan.ok` is true. The backend `content/facade.rs:466-469` refuses warnings unless `force`.
- **What happens:** `plan.ok` is true when there are only warnings. Common warnings include an optional dependency that's incompatible, a conflict with an installed project, "file already exists and will be replaced", and an incompatible main version with "show incompatible" on (`plan.rs:191,245,274,295,361,457`). The task then fails with "This install needs your confirmation first." No UI ever resends with force (see BE-CONTENT-07: the card says Installed anyway).
- **Expected:** A confirm dialog lists the warnings, with "Install anyway" sending `force=true`.
- **Suggested fix:** If `plan.problems` has any `level == "warning"`, show a confirm (reuse the switch-version confirm pattern in `vx-ui-pages/src/instance/versions.rs:228`) before calling `install_content(..., force=true)`.

### [BROKEN] Data packs from Discover always fail: no world is ever chosen  (BE-CONTENT-09)
- **Where:** `vx-ui-discover/src/bridge.rs:172-179` always sends `world = ""`. The backend `content/facade.rs:344-348` requires an existing world. `list_instance_worlds` has no caller.
- **What happens / repro:** Discover → Content: Data packs → Install. It fails with "Pick the world this data pack is for…". There is no world picker, so data packs can never be installed.
- **Expected:** A world picker (filled from `list_instance_worlds`) appears for kind `datapack`.
- **Suggested fix:** Add a world dropdown to the Discover filters, shown when the kind is datapack, and pass it as argument 5 of `plan_content_install`/`install_content`.

### [BROKEN] Server "Remove" has no confirm, works by index, and can delete two different servers on a double click  (BE-CONTENT-10)
- **Where:** `vx-ui-instance_more/src/page.rs:387-392` (no confirm, no in-flight guard). `vx-content/src/servers.rs:204-209` (remove by index). `servers.rs:161-168` (read-modify-write with no mutex).
- **What happens / repro:** Instance → Servers → click Remove twice quickly on row 0. Call 1 removes entry 0. Call 2 reads the list again and removes the new entry 0, a different server. Two concurrent `update_server`/`add_server` calls can also lose one edit. `servers.dat_old` keeps only the last state.
- **Expected:** A confirm step, then removal of exactly the server the person clicked.
- **Suggested fix:** UI: use `confirm::ask` (as Backups → Delete does) and disable the row while the call runs. Backend: take an expected address (`remove_server(iid, index, address)`) and refuse if the entry at `index` no longer matches. Add a `Mutex<()>` in `Servers` around read+write.

### [NEEDS FIXING] Discover "Worlds" shows an Install button that always errors  (BE-CONTENT-11)
- **Where:** `vx-ui-discover/src/model.rs:154-158` (`can_install` only looks at `cannot`, which Modrinth and CF hits never set). `content/facade.rs:303-304,327-330`.
- **What happens:** Install on a world hit fails with "View world downloads on CurseForge."
- **Suggested fix:** For `kind == "world"`, set `can_install=false` and show an "Open page" button that calls `open_content_page` with the hit URL.

### [NEEDS FIXING] Some quick content changes skip the per-instance busy lock  (BE-CONTENT-12)
- **Where:** `content/bridge.rs`: `set_active_shader` (:348), `add_pack_file` (:401), `add_pack_dropped` (:424), `save_shader_preset`, `apply_shader_preset`, `restore_shader_preset` and `delete_shader_preset` (:461-476), and `keep_newest_mods` (:551). They check only that the game isn't running (`idle`).
- **What happens:** They can run while a modpack update, an install or `update_mods` holds the instance. `keep_newest_mods` in particular deletes jars that a running `Applier` may be replacing, and that breaks undo's "exists again" check. The other methods (`set_mod_enabled`, `remove_mod`, `set_pack_enabled`, `remove_pack`, `reorder_packs`, `remove_datapack`) already use `guard_op`.
- **Suggested fix:** Wrap each of these in `s.guard_op(&iid, true|false, || …)`.

### [NEEDS FIXING] Removing a mod or pack says "removed from this instance" but offers no Undo  (BE-CONTENT-13)
- **Where:** `vx-ui-pages/src/instance/content.rs:288-310`. `remove_mod` and `remove_pack` return a change id, and `undo_mod_change`/`undo_pack_change` exist but are never called.
- **What happens:** The file goes to Trash. The only way back is Settings → Trash, and the UI doesn't say so.
- **Suggested fix:** Add a toast after the remove: "Moved to Trash · Undo", calling `undo_mod_change` or `undo_pack_change` with the returned id. At minimum, change the confirm text to "It goes to the Trash."

### [NEEDS FIXING] CurseForge files with no sha1 are checked by size only; md5 is ignored  (BE-CONTENT-14, earlier L5)
- **Where:** `content/curseforge.rs:205-232,308-316`, `modpack/resolve.rs`.
- **What happens:** When CF lists only algo 2 (md5), the file is accepted if its size matches. Files with neither sha1 nor size are now refused, which is better than before.
- **Suggested fix:** Pass the algo-2 hash through as `md5` in `Item` (the downloader would need md5 support), or refuse when sha1 is missing.

### [NEEDS FIXING] `set_instance_cover` accepts any local path from the caller and nothing uses it  (BE-CONTENT-15)
- **Where:** `vx-content/src/bridge.rs:289-298`.
- **What happens:** The bridge copies any readable file the caller names into the instance folder as its cover (`cover::copy_in`). The UI uses `pick_instance_cover` (a shell file dialog) instead, so this method is dead surface that takes a raw path.
- **Suggested fix:** Remove it (and its `NATIVE_ONLY` entry), or keep it Rust-internal behind `choose_cover`.

### [NEEDS FIXING] Leftover web-UI `/modicon/{token}/…` URLs in `list_mods`  (BE-CONTENT-16)
- **Where:** `content/bridge.rs:509-523`.
- **What happens:** Each mod row gets an `icon` URL for a web server the native app doesn't run. The UI uses `icon_path`. This is harmless dead data.
- **Suggested fix:** Drop the `icon` field and `shots_token` use here.

### [NEEDS FIXING] Out-of-date message for modpacks in `plan_content_install`  (BE-CONTENT-17)
- **Where:** `content/facade.rs:336-340`: "Installing modpacks is not available yet. Open it on the website for now."
- **What happens:** Modpacks are installable through `install_modpack`. Any caller that routes kind `modpack` through the generic path gets a wrong message.
- **Suggested fix:** Change it to "Modpacks are installed as a new instance (install_modpack)", or make it point to the right flow.

### GOOD
- **BE-CONTENT-G01:** The per-instance busy lock now exists (`TaskManager::try_start_instance`/`guard_instance`, `ContentServices::guard_op`). Install, update, modpack install/update, export and delete_instance all take it, and launch is refused while a task holds the instance (`vx-game/src/launch/launcher.rs:264`). Earlier M2 is fixed.
- **G02:** A modpack update removes overrides the new version dropped, keeps the player's edits and records them (`modpack/state.rs:205-214`, `dropped_overrides`). Earlier H1 is fixed.
- **G03:** Rollback bookkeeping is complete. The given-change branch extends `added` with `touched` (`content/apply.rs:283-287`), and `merge_overrides` pushes to `added` before the move. Earlier M1 is fixed.
- **G04:** Program detection covers downloaded items too: executables anywhere, plus loose jars outside `mods/`, case-insensitive (`modpack/mod.rs:342-369`). Earlier M3 is fixed.
- **G05:** `set_loader` runs before the history commit, and the old loader is restored on failure (`modpack/mod.rs:913-929`). Earlier M4 is fixed.
- **G06:** Earlier L1 (trash `.jar.disabled` suffix), L2 (all-or-nothing restore check), L3 (update-all title from `plans[0]`), L4 (`seen` includes the resolved project id), L6 (handle idle time counts reads and writes) and L7 (case-insensitive path regex and `disabled_path`) are all fixed.
- **G07:** The modpack update flow on Overview works: check → preview task → confirm text → update task → reload, with task events and an early-end check (`vx-ui-pages/src/instance/modpack.rs`). Its fields match `check_modpack_update`, `get_modpack_preview` and `info`.
- **G08:** Discover modpack install for packs that need no review: fetch → wait → review → install → wait, with the handle discarded on every failure.
- **G09:** Mod enable and remove: the UI sends `mods/<file>` paths (`model.rs:206`), and the backend validates them and uses the trash.
- **G10:** Resource pack enable and remove by pack id, and shader select/deselect (an empty id) through `set_active_shader`.
- **G11:** "Add resource packs/shaders" goes through the shell file picker (`dialogs.rs:185`) to `pack_install.add`, with the game-running check.
- **G12:** Change-version picker: it lists versions with `all=true`, and the backend returns warnings as a confirmation request before starting a task (`content/bridge.rs:613-623`). Only the finish detection is broken (BE-CONTENT-05).
- **G13:** Search: parameters are validated (sources, sort, loader, category, page ≤ 200, query ≤ 100), and installed/installing flags come per hit.
- **G14:** `list_content_versions` and `plan_content_install`: argument order matches the UI (`content_versions_args`, the install args).
- **G15:** Server ping: the address is read from the file, never from the UI. It has a 3 s deadline, a separate SRV timeout, DNS on a helper thread, reply and favicon caps, and at most 64 servers.
- **G16:** `servers.dat` writes go through a temp file, keep an `_old` backup, are refused while the game runs, and keep unknown entries.
- **G17:** Servers list, add, edit and ping: the UI arguments match the bridge (`vx-ui-instance_more/src/lib.rs:606-750`).
- **G18:** Screenshots list, delete one, Save as (shell save dialog) and Open folder are wired and validated.
- **G19:** Cover pick (`pick_instance_cover` → `choose_cover`), clear cover (`vx-ui-home`) and icon upload are wired.
- **G20:** `keep_newest_mods` from the notifications panel works, and its per-delete error carries the `change_ids` done so far.
- **G21:** `open_content_page` asks before opening unknown hosts and records an audit entry. The servers page sends `confirmed=true` only for the hard-coded EULA link.
- **G22:** Path safety (`inside`, `safe_relative`, reserved `.vortex`, zip-by-index, size caps) still holds in the code I touched.

## Earlier review status (/mnt/project-files/reviews/03-content-mods-modpacks.md)
| Earlier | Status |
|---|---|
| H1: overrides dropped by the new version never removed | **fixed** (`modpack/state.rs:205-214`) |
| M1: rollback fails with an in-flight file | **fixed** (`content/apply.rs:283-287`; `merge_overrides` pushes `added` before `mv`) |
| M2: no per-instance exclusion | **fixed** (busy lock; launch guarded). Remaining gaps are listed in BE-CONTENT-12 |
| M3: required-file check skips downloaded items | **fixed** (`modpack/mod.rs:342-369`) |
| M4: history committed before `set_loader` | **fixed** (`modpack/mod.rs:913-929`) |
| L1: restored disabled mod invisible | **fixed** (`trash.rs:31-45`) |
| L2: undo from trash not atomic | **fixed** (`mods/manager.rs:293-296`, `check_restorable` first) |
| L3: update-all names the wrong mod | **fixed** (`mods/updates.rs:172`) |
| L4: main project planned twice via slug | **fixed** (`content/plan.rs:157-159`) |
| L5: CF files with no sha1 unverified | **partly fixed**: size check, malformed sha1 dropped. md5 still unused (BE-CONTENT-14) |
| L6: modpack handle expires during a slow download | **fixed** (`modpack/files.rs:36-45`, idle counts reads and writes) |
| L7: upper-case `.JAR` can't be toggled | **fixed** (`mods/manager.rs:21-22`, `content/store.rs:22`) |
