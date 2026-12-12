# Test audit (2026-11-27)

> **Update 2026-12-12.** The Python tree (and with it the oracle tests, the Python fake servers, `tools/rust_ledger/`, the
> web UI `vortexmc/ui` and the node tests) was removed; it lives on branch `python-archive` (see `docs/ARCHIVE.md`). Each
> finding in section 1 now carries its status. Sections 2 to 3f and the appendices describe the tree as it was on
> 2026-11-27 and are kept as a record; most of their items are gone or moot.

Worktree `ui-revamp-7e3949`, branch `claude/test-audit-e55074`, commit `0c33152`. Read-only: nothing was deleted, edited
(except this new, uncommitted file), compiled or run, apart from `tools/rust_ledger/check_cases.py` (passes) and
scratch Python scripts that parse the sources.

## Answer

- **Rust: 1732 tests, all wired in.** 473 `.rs` files, none outside a module tree or test target. One `#[ignore]`.
  No exact duplicate bodies, no `assert!(true)`-style tests, no feature or cfg that hides tests from Linux CI.
- **No Rust test is safe to delete as things stand.** Best candidate: `vx-ui/tests/golden.rs` (1 test), after ledger edits.
- **About 30 Rust tests test code the app never calls** (all but one in `vx-ui`). Delete code and test together, or wire
  the code in. This is a product decision, not a test cleanup.
- **Python: 139 files, 1560 tests, none run by CI or by any Rust test.** Deleting them saves no CI time. 37 files
  (545 tests) are pinned by a CI gate; 8 helper modules are needed by the Rust tests.
- **Separate problem:** the CI step `cargo xtask ledger check --upto 8` would fail on this tree (13 `todo` rows). *Resolved 2026-12-12: no `todo` rows remain.*

## 1. Gates found on the way (read before removing anything)

| Gate | Runs in CI | What it enforces | Effect on removal |
|---|---|---|---|
| `check_cases.py` | yes | every `test_*` in 37 mapped Python files is mapped; mapped Rust file and fn exist (512 distinct Rust refs) | deleting a mapped Python file or a mapped Rust test fails it |
| `xtask ledger check --upto 8` | yes | row status, non-empty `test` text, registered bridge methods | does **not** check that the cited test exists |
| `xtask uiledger check` | **no** | row status, `rust_path` exists | does not check test names |
| `vx-ui/tests/u9.rs::every_done_or_verified_row_names_a_test_that_exists` | yes (cargo test) | cited UI-ledger tests exist | loose: text search for the last `::` segment, so `mod::tests` always passes; a `--test X` ref needs the file |

Findings (status as of 2026-12-12):
1. **Ledger gate red.** *Resolved 2026-12-12 (it was already 0 `todo` rows when rechecked).* The backend ledger now has no
   `todo` rows; `cargo xtask ledger check --upto 8` is the only gate left (`check_cases.py` went with `tools/`).
2. **Stale proof.** *Resolved 2026-12-12.* The 140 `route` rows and the `test/test_ui_bundle` row cited
   `tests/test_ui_bundle.py`; `test/test_webview_smoke` cited `webview_smoke.rs`. All are now `n/a` with a "Retired
   2026-12-12" note that points to branch `python-archive`. So are 71 `test` rows in all (those two included) whose Python test or Rust port
   was removed; 10 more rows lost only the removed file from their `test` text. 320 case-map entries
   (`docs/rust-rewrite/cases/`) whose Rust test no longer exists became `na` with the same note. The ledger check
   still does not verify that a cited test exists; nothing replaced `check_cases.py`.
3. **Silent passes.** *Changed 2026-12-12: moot.* The oracle and fake-server tests that returned early without Python were
   removed with the Python tree, and `VX_REQUIRE_ORACLE` no longer appears in code or the workflow (it remains only in the
   dated log entries of `Decisions.md`). The node tests (`layouts.rs`, `ui_contract.rs`, `ui_wiring.rs`) no longer exist
   either, so there is no `node` skip to harden and no need for `actions/setup-node` or `VX_REQUIRE_NODE`. No Rust test
   starts Python or node now.
4. The cutover checklist no longer exists; it said the webview shell and the webview UI were "not removed". Both are gone
   (the Python tree is archived, see `docs/ARCHIVE.md`). *Resolved.*
5. **Over-deletion repaired 2026-12-12.** The removal also took tests that need neither Python nor the old UI. Restored:
   `shell.rs::golden_recordings_match_for_core_methods` and `golden_validation_cases_match_for_phase5_and_6_methods`
   (they read `tests/golden_bridge/*.json`, which is kept), and in `shell_settings.rs`
   `old_settings_upgrade_without_changing_the_window`, `palette_recent_refuses_anything_but_short_ids`,
   `palette_recent_keeps_good_ids`. The three static-UI tests of that file stay removed (they read `vortexmc/ui`).

## 2. Safe to remove now

| Item | Tests | Why | Evidence / dependency | Confidence | Saving |
|---|---|---|---|---|---|
| `tools/real_wheel.py` | 0 | no file refers to it | repo-wide name search; committed 2026-11-22 for real-window QA, may be used by hand | unsure | none |
| `tools/perf_switch.py` | 0 | webview frame timing (playwright) | only self-reference | likely | none |
| `tools/leatherlayout_qa.py` | 0 | webview screenshot QA | only self-reference | likely | none |
| `tools/rust_ledger/make_cases.py`, `update_rows.py`, `mark_bridge.py`, `mark_u4.py` | 0 | one-shot ledger editors | only self-reference | likely | none |

No test file is in this table: every test either runs, or is referenced by a ledger or case map.

## 3. Safe after something else happens

### 3a. `crates/vx-ui/tests/golden.rs` (1 test) - likely redundant with `u9.rs`
- `golden.rs` compares the Home chrome of 18 layout x theme pairs with the webview screenshots. The `u9.rs` matrix test
  compares all 5 layouts x 6 themes x every golden screen (Home included), same tolerances (14 / 40).
- Not identical: sample rectangles differ slightly, `golden.rs` forces `nav: sidebar` for the VortexMC layout, and it has
  a "disputed" exemption for glass rail/bar that `u9.rs` lacks.
- **First:** 20 UI-ledger rows cite `--test golden`; repoint them, or the u9 ledger test fails.
- Confidence: likely. Saving: one test binary to compile and link, and 18 renders. Not measured.
- Related: stage 1 and Graphite changed the look; Decisions.md says neither golden test has run since. Both may become
  obsolete if the redesign leaves the webview screenshots behind (that would also retire `docs/native-ui/golden`, 26 MB).

### 3b. Rust tests of code the app never calls (30 tests; 197 functions, about 1,870 lines)
Method: a function is "unused" when its name appears in no non-test Rust code, except inside other unused functions, and
in no string. Test hooks were excluded. This is a name-based heuristic, not a compiler result; I grep-checked about 20.
158 tests touch at least one such function; the 30 below call nothing else of substance.

- **First:** decide per module whether the Slint UI should use the function. Several describe behaviour (dialog Tab trap,
  radio and slider keys, menu type-ahead, drag over a drop zone): a passing test here does **not** show the app does it.
  I did not check whether the `.slint` files re-implement them.
- Rows marked "ledger" are named by UI-ledger rows; removing them fails the u9 ledger test (unless the ref is module-only).
- Confidence: likely (unused), unsure (should be removed). Saving: negligible run time; compile saving not measured.
- To confirm properly once RAM is free: narrow `pub` to `pub(crate)` and let the `dead_code` lint list them.

| Test | Ledger rows naming it |
|---|---|
| `vx-shell/tests/platform.rs::window_progress_maps_states_and_clamps` | - |
| `vx-ui/src/colorcore.rs::palette_matches_the_js` | - |
| `vx-ui/src/session.rs::scroll_waits_for_content_then_gives_up` | - |
| `vx-ui/src/chrome_parts.rs::titlebar_switch_and_buttons` | - |
| `vx-ui/src/chrome_parts.rs::topbar_crumb_and_hairline` | 1 |
| `vx-ui/src/chrome_parts.rs::rail_slides_only_when_the_width_changes_and_motion_is_on` | 1 |
| `vx-ui/src/chrome_parts.rs::alive_switch_and_rail_redraw_rule` | 5 |
| `vx-ui/src/layout_pages.rs::segmented_wraps_both_ways` | 2 |
| `vx-ui/src/layout_pages.rs::side_tip_goes_right_then_left_never_below` | 1 |
| `vx-ui/src/theme.rs::six_themes` | - |
| `vx-ui/src/layout_dialogs.rs::java_and_offline_dialogs_make_the_js_calls` | 2 |
| `vx-ui/src/u5/worlds.rs::shelf_and_drop_mode` | - |
| `vx-ui/src/pages/hz/mods.rs::mod_files_are_recognised_by_extension_case_insensitively` | - |
| `vx-ui/src/kit/ui.rs::button_states_never_change_width_and_block_clicks_when_busy` | - |
| `vx-ui/src/kit/ui.rs::badge_classes` | - |
| `vx-ui/src/kit/ui.rs::skeleton` | - |
| `vx-ui/src/kit/dropzone.rs::drag_only_knows_mime` | - |
| `vx-ui/src/kit/sound.rs::hooks` | - |
| `vx-ui/src/kit/dialog.rs::initial_focus_prefers_field_then_primary_then_safe_button` | - |
| `vx-ui/src/kit/dialog.rs::tab_is_trapped_both_ways` | 1 |
| `vx-ui/src/kit/dialog.rs::origin_is_clamped_into_the_dialog` | - |
| `vx-ui/src/kit/controls.rs::radio_arrows_choose_and_wrap` | - |
| `vx-ui/src/kit/controls.rs::slider_maths_and_keys` | - |
| `vx-ui/src/kit/controls.rs::field_note_precedence` | - |
| `vx-ui/src/kit/controls.rs::glide_geometry` | 1 |
| `vx-ui/src/kit/menu.rs::roles` | - |
| `vx-ui/src/kit/menu.rs::select_face_typeahead_wraps_and_skips_disabled` | 7 |
| `vx-ui/src/kit/menu.rs::context_keys` | 2 |
| `vx-ui/src/kit/lightbox.rs::wheel_and_double_click` | - |
| `vx-ui/src/kit/float.rs::popover_focus_and_menu_keys` | 2 |

### 3c. Rust tests that only check the old webview files (after `vortexmc/ui` is deleted)
About 66 tests (50 `vx-ui`, 14 `vx-shell`, 2 `vx-core`; heuristic count) read `vortexmc/ui`. They fail, not skip, if the
files go (except the node ones, which may skip). Keep them while the tree stays.

- **Old app only** (assert about the JS/CSS/HTML, nothing about the Rust app): `ui_wiring.rs` `js_parses`,
  `html_and_route_references_exist`, `replace_children_never_gets_a_bare_null`, `files_stay_under_400_lines`,
  `mock_implements_every_method`; `shell_settings.rs` `mark_is_a_plain_mask_with_no_script_or_link`,
  `nothing_uses_the_old_popovers_in_the_top_bar`; `appearance_api.rs::preboot_reads_every_boot_value`.
  8 tests, all pinned by case maps (`test_ui_wiring`, `test_shell`, `test_theme_system`): change the map entry to `na`
  with a reason in the same commit. Confidence: likely.
- **Rust against JS parity** (the `calls_match_the_js` family in `u5/*`, `u7/*`, `kit/calls.rs`, `layout_calls.rs`;
  `ui_contract.rs`; `layouts.rs::registry_matches_the_js_source`; `fonts.rs`): they also hold Rust-side assertions (call
  names, argument order, limits). Trim the JS half, do not delete the test. Confidence: likely.
- `ui_wiring.rs::every_backend_method_is_used_by_ui_and_vice_versa` and
  `shell.rs::every_ui_call_is_a_ledger_method_and_every_registered_method_is_called` measure "used by the UI" against the
  **old JS**. A bridge method added only for the Slint UI would fail them. Replace rather than delete.
- Also needs the Python/JS tree: `layouts.rs::the_python_config_lists_the_same_layouts` (`include_str!` of
  `core/config.py`, a compile error if the file goes).

### 3d. Rust oracle tests (when the Python tree goes)
About 330 tests (heuristic; mostly `vx-shell`, `vx-game`, `vx-content`, `vx-net`) start Python: either a comparison with
Python (`py_oracle.py`) or a Python **fake server** (`fakeserver_ctl.py`, `fake_ctl.py`, `horizon_fx.py`). **Keep.** The
fake-server ones are the main integration tests of the Rust backend. Removing Python requires porting the fakes first,
and only the comparison tests would then be removable.

### 3e. Python tests (`tests/test_*.py`)
Not run anywhere automatically (no `pytest` step in the workflow; no Rust test or oracle script imports a `test_*.py`).
They are the reference for the port, so "unneeded" starts when the owner drops that reference. Deleting them needs: the
case map removed for mapped files (or `check_cases.py` fails), and ledger text left pointing at nothing (no gate notices;
`gen_ledger.py` / `gen_ui_ledger.py` re-runs would drop the rows - not verified). Full file list in appendix A.

| Group | Files | Tests | Verdict | Confidence |
|---|---|---|---|---|
| Pinned by a case map | 37 | 545 | keep, or remove with their map | certain |
| Backend ledger row still `todo` (unported cases) | 21 | 237 | **keep**: only record of unported behaviour | certain |
| Row `done`, no case map, no playwright | 56 | 567 | safe after Python reference is dropped | likely |
| Browser (playwright), not mapped or todo | 24 | 207 | old webview app only; first candidates once the UI tree is dropped | likely |
| `test_imports.py` (row `n/a`) | 1 | 4 | Python import smoke; removable now if nobody runs pytest locally | likely |

27 files (232 tests) import playwright, across these groups: they exercise only the webview app. Some `todo` rows say a
case "fails identically on Python"; I ran no Python test, so I do not know how many pass today.

Exception: `test_whatsnew_in_step.py` (3 tests) checks `packaging/sync_whatsnew.py`, which `xtask package` still runs;
port it before removing it (likely).

Helpers in `tests/`:
- **Keep (Rust needs them):** `contentfx`, `fakeely`, `fakehorizon`, `fakemsa`, `fakeserver`, `nativefx`, `packsfx`,
  `worldfx`; `golden_bridge/*.json` (read by 3 Rust tests); all of `vortexmc/` they import. `contentfx`, `worldfx` and
  `packsfx` import `pytest`, so CI must keep installing it.
- Go with the Python tests: `conftest.py`, `healthfx`, `horizonmodsfx`, `importfx`, `layoutfx`, `nativefx_api`,
  `prismfx`, `worldmovefx`, `golden/*.json` (certain).
- `perf_hero.py`, `perf_budget.py`: manual webview timing scripts, imported by nothing (likely removable; they have
  `n/a` ledger rows).
- No separate JS test files exist (no `*.test.js` / `package.json` tests). JS cases run through pytest + node.

### 3f. Other `tools/` scripts
| Script | Used by | Verdict |
|---|---|---|
| `rust_ledger/check_cases.py` | CI | keep |
| `rust_ledger/py_oracle.py`, `fake_ctl.py`, `fakeserver_ctl.py`, `horizon_fx.py` | Rust tests | keep |
| `rust_ledger/bench_downloader.py` | comment on the ignored `throughput` test | keep with that test |
| `preview.sh`, `preview/*.py`, `real_window*.sh` | current redesign work | keep |
| `native_ui/capture_golden.py`, `ui_snapshot.py`, `critlayout_qa.py` | regenerate the goldens (docs; import / "as ... does") | keep while goldens stay |
| `native_ui/build_fonts.py` | `fonts.rs`, font ledger | keep |
| `check_strings.mjs`, `build_icons.py`, `icons.txt` | pytest tests; the JS UI | with the webview tree |
| `ui_qa.py`, `ui_inventory.py`, `prismlayout_qa.py`, `xmcllayout_qa.py`, `trace_mark.py`, `make_icon.py` | old docs only | webview or one-off; removable once nobody needs them (likely; `make_icon.py` may be wanted for the icon) |
| `collect_licenses.py` | `xtask/src/licenses.rs` says it replaces it | likely removable; `THIRD_PARTY_LICENSES/python` came from it |
| `gen_ledger.py`, `gen_ui_ledger.py`, `record_golden.py`, `audit_sample.py`, `mark_owner.py`, `mark_u5/7/8/9.py` | docs / comments | ledger history; remove when ledgers are frozen (unsure) |

`packaging/sync_whatsnew.py` is run by `xtask package`; `make_update.py` / `release_notes.py` are referenced by Rust
code or tests. Not test scripts; keep.

## 4. Keep (looked suspicious, is fine)

- `vx-net/tests/downloader.rs::throughput`, the only `#[ignore]`: a manual benchmark, costs nothing in CI.
- `vx-net/tests/queue.rs::child_download_for_kill_test`: no assert on purpose; the child process that
  `kill_the_process_mid_download_and_resume` kills.
- `vx-shell/tests/horizon_mods_safety.rs::safe_mode_starts_even_with_a_stale_build`: asserts through `unwrap()`.
- `#![cfg(unix)]` / `linux` files (`delete_guard`, `discord`, `open_url`, `open_folder`, `horizon_bridge`): run on the
  Linux CI leg.
- Repeated names (`calls_match_the_js` x12, `gate_rules` x2): different bodies, different modules.
- `xtask` (2) and `vx-ledger` (2) tests: they test the gates.

## 5. Where time could be saved (not removals, none measured)

- `u9.rs` has a fixed 15 s soak on every run (`VX_SOAK_SECS` default). Certain; a shorter default saves up to that.
- 85 integration-test binaries, 25 of them in `vx-shell` (which links the UI by default). Merging files into fewer
  binaries usually cuts link time and peak disk use; unmeasured, and case maps / ledger rows name file paths.
- CI installs `requirements-dev.txt` (playwright, Pillow, ruff, pip-audit, pytest-timeout) but runs none of them; only
  `pytest` is imported by the fixtures. Likely a small saving.
- The Windows leg runs only `vx-shell`, `vx-core`, `vx-game` tests; nothing to remove there.

## 6. Not checked

- No `cargo build`, `test`, `clippy` or `xtask`; no pytest. Whether any test passes, is flaky or is slow is unknown.
- No coverage data. "Tests that overlap without identical text" was only examined for the golden pair.
- Assertion quality was checked mechanically (any assert / panic / helper that asserts), not read test by test.
- Counts for 3b-3d come from name-based scripts; macro-generated tests would not be counted.
- Slint-side behaviour, `spikes/`, `proxy/worker.js`, and `main` (no work done there) were not audited.
- `graphify query` was used for orientation; the graph is stale and was not updated. Exact checks used text parsing.

## Appendix A. Python test files (`B` = playwright)

**Pinned by a case map: 37 files, 545 tests.** `test_api` 9, `test_app_api` 4, `test_appearance` 17, `test_data_folder` 13, `test_feel_api` 7, `test_hardening` 30, `test_hardening_runtime` 16, `test_health` 27, `test_hero_backend` 6, `test_hero_logic` 5, `test_home_media` 9, `test_horizon` 19, `test_horizon_channels` 20, `test_horizon_mods` 20, `test_horizon_mods_safety` 24, `test_horizon_native` 32, `test_horizon_native_build` 19, `test_horizon_native_profiles` 23, `test_horizon_native_trust` 14, `test_horizon_registry` 11, `test_horizon_shots` 14, `test_horizon_skins` 5, `test_horizon_ui_browser` 11 B, `test_launch` 14, `test_microsoft` 30, `test_mojang` 14, `test_notifications` 12, `test_onboarding` 10, `test_packs_horizon` 8, `test_release_notes` 3, `test_release_notes_feed` 12, `test_repair_crash_security` 12, `test_shell` 12, `test_theme_system` 27, `test_ui_wiring` 8, `test_updater` 23, `test_world_transfer_horizon` 5

**Ledger `todo`: 21 files, 237 tests.** `test_accounts_instances` 9, `test_alive` 12, `test_build_rechecks` 2, `test_console_feed` 4, `test_design` 15, `test_elyby` 23, `test_elyby_launch` 17, `test_glass` 6, `test_hero_browser` 13 B, `test_local_skins` 6, `test_menu_in_dialog_browser` 1 B, `test_microsoft_flows` 22, `test_motion` 9, `test_open_folder` 11, `test_owner_gate` 12, `test_packaging` 4, `test_perf` 17, `test_perf_feel` 1, `test_prefetch` 11, `test_security_center` 21, `test_trust_features` 21

**Browser only (unmapped, ledger done): 24 files, 207 tests.** `test_a11y_browser` 14 B, `test_alive_browser` 5 B, `test_backdrop_glass` 10 B, `test_background_cache` 5 B, `test_content_browser` 10 B, `test_elyby_browser` 4 B, `test_home_browser` 3 B, `test_home_browser_p5` 11 B, `test_import_browser` 5 B, `test_instances_browser` 11 B, `test_layout_theme_matrix` 1 B, `test_layouts` 10 B, `test_login_browser` 5 B, `test_media_browser` 6 B, `test_motion_browser` 15 B, `test_old_settings_render` 3 B, `test_packs_browser` 10 B, `test_palette` 11 B, `test_security_browser` 5 B, `test_settings_rethink` 8 B, `test_shell_browser` 17 B, `test_system_browser` 11 B, `test_theme_browser` 21 B, `test_ui_browser` 6 B

**Ledger done, unmapped, no playwright: 56 files, 567 tests.** `test_auth_redaction` 7, `test_content_install` 21, `test_content_rules` 11, `test_critlayout` 14, `test_critlayout_pages` 20, `test_discord` 10, `test_download_queue` 14, `test_downloader` 14, `test_events_tasks` 5, `test_i18n` 7, `test_icon_cache` 5, `test_icons_render` 2, `test_import_detect` 11, `test_import_launchers` 10, `test_importers` 23, `test_importers_copy` 25, `test_instance_icons` 6, `test_java` 9, `test_js_store` 1, `test_layout_fallback` 2, `test_leatherlayout` 7, `test_loaders` 16, `test_logparse` 5, `test_longpath` 3, `test_mod_icons` 5, `test_modpacks` 17, `test_mods` 14, `test_offline_skin_server` 3, `test_packs` 26, `test_packs_shaders` 13, `test_paths_config` 9, `test_prismlayout` 16, `test_prismlayout_pages` 10, `test_prismlayout_windows` 14, `test_removal` 6, `test_repair_rechecks` 3, `test_secrets` 10, `test_security` 6, `test_servers` 11, `test_skin_catalog` 10, `test_skin_override` 3, `test_soft_model` 3, `test_storage_usage` 9, `test_task_pill` 1, `test_taskbar` 9, `test_trash` 15, `test_ui_compat` 3, `test_ui_import_fuzz` 6, `test_whatsnew_in_step` 3, `test_window_ctl` 8, `test_window_state` 8, `test_world_transfer` 16, `test_world_trash` 19, `test_worlds` 17, `test_xmcllayout` 13, `test_xmcllayout_pages` 13

**Import smoke: 1 files, 4 tests.** `test_imports` 4

## Appendix B. Functions no app code calls (heuristic)

- `vx-ui/src/chrome_parts.rs`: bar_edge, chip_menu, crumb, fx_attr, grip_size, max_button, nav_current, rail_redraws_on_game, rail_redraws_on_task, rail_slide, rail_tip_needed, rail_tip_side, rail_tip_top, rail_toggle_label, titlebar_on
- `vx-ui/src/motion.rs`: added_keys, all_keyframes, at_rest, ease_from, flip_deltas, linear_ease, overshoot, parse_bezier, parse_keyframes, parse_linear, parse_transform, settle_time, spring_at, spring_curve, tween_at
- `vx-ui/src/layout_dialogs.rs`: backup_list_call, backup_name, backup_restore_call, confirm_download, delete_backup_call, download_title_key, java_download, offline_ok, ok_enabled, remove_loader, remove_loader_call, remove_server_call, rename_group, set_sub, sub_visible
- `vx-ui/src/layout_pages.rs`: dock_is_first_run, find_key, horizon_rows, is_create_game, is_enter, seg_step, side_tip, status_changed, up_down, xmcl_more_tabs
- `vx-ui/src/kit/controls.rs`: field_note, glide_box, label_raised, radio_next, slider_fraction, slider_key, slider_value, tab_index
- `vx-ui/src/pages/home.rs`: last_instance, particle_kind, plain_hero, quick_actions, row_menu, skin_key, tint_for
- `vx-ui/src/kit/menu.rs`: active_item, context_anchor, is_context_key, opens_closed, restores_focus, role_of, select_type_next
- `vx-ui/src/kit/lightbox.rs`: backdrop_click, double_click, is_zoomed, pan_end, pan_move, pan_start, wheel
- `vx-ui/src/presets.rs`: build_preset, file_slug, return_to_default, route_instance, sync_binding, sync_page_accent
- `vx-ui/src/pages/accounts.rs`: avatar_status_label, call_remove, chip_label, plate_status, skin_href
- `vx-ui/src/layout_calls.rs`: delete_shots, ping_servers_all, restore_trash_copy, set_config_section
- `vx-ui/src/kit/ui.rs`: badge_class, button_view, chip_remove_label, skeleton_lines
- `vx-ui/src/kit/dropzone.rs`: drag_leave, drag_ok, drag_over, key_opens_picker
- `vx-ui/src/kit/dialog.rs`: answer_for, initial_focus, origin_from, trap_tab
- `vx-ui/src/kit/tasks.rs`: group_view, next_render_in, resume_offer, speak
- `vx-ui/src/kit/float.rs`: is_open, menu_keys_next, page_moved, popover_restores_focus
- `vx-ui/src/pages_u5/mod.rs`: ignore_reason_flow, install_on, page_held, scroll_mods
- `vx-ui/src/ui_u4.rs`: login_event, sync_calls, take_navigations
- `vx-ui/src/overlay.rs`: any_open, is_warm, swipe_dismisses
- `vx-ui/src/u5/console.rs`: level_class, lines_json, resync_due
- `vx-ui/src/u5/removal.rs`: instance_id_of, merged_info, world_restored_toast
- `vx-ui/src/kit/sound.rs`: clicks, toast_cue, toggle_cue
- `vx-ui/src/kit/colorpicker.rs`: aria_now, aria_text, to_json
- `vx-ui/src/session.rs`: restore_step, scroll_to_restore
- `vx-ui/src/u5/worlds.rs`: drop_mode, shelf_targets
- `vx-ui/src/u5/views.rs`: is_built, scroll_after_change
- `vx-ui/src/u5/header.rs`: after_delete_hash, undo_hash
- `vx-ui/src/pages/discover.rs`: load_categories, refresh_installed
- `vx-ui/src/pages/import.rs`: extras_view, set_mc
- `vx-ui/src/pages/login.rs`: counting, password_len
- `vx-ui/src/pages/hz/mods.rs`: add_dropped, is_mod_file
- `vx-ui/src/kit/states.rs`: inline_error, skeleton_rows
- `vx-ui/src/kit/vlist.rs`: measure_many, reset_heights
- `vx-ui/src/pages_u7/mod.rs`: page_mut_env, preview_dirty
- `vx-shell/src/taskbar.rs`: window_progress
- `vx-core/src/security.rs`: forget_secrets
- `vx-core/src/fsutil.rs`: write_private
- `vx-core/src/secrets.rs`: require
- `vx-ui/src/skin_viewer.rs`: is_clean_click
- `vx-ui/src/tokens.rs`: resolve_all
- `vx-ui/src/colorcore.rs`: palette_json
- `vx-ui/src/hero_extra.rs`: supported_known
- `vx-ui/src/theme_editor.rs`: token_table
- `vx-ui/src/color.rs`: to_hex
- `vx-ui/src/imgcache.rs`: get_or_load
- `vx-ui/src/prefetch.rs`: pointer_down
- `vx-ui/src/theme.rs`: theme_names
- `vx-ui/src/u5/performance.rs`: recommended_badge
- `vx-ui/src/u5/issues.rs`: has_ignored
- `vx-ui/src/u5/export.rs`: disabled_flag
- `vx-ui/src/u5/overview.rs`: mods_count_needed
- `vx-ui/src/u5/card.rs`: plain_click
- `vx-ui/src/u5/mods.rs`: switched_toast
- `vx-ui/src/pages/packs.rs`: set_running
- `vx-ui/src/pages/wizard.rs`: parse_accent
- `vx-ui/src/pages/install.rs`: version_filters
- `vx-ui/src/pages/skin.rs`: sort_visible
- `vx-ui/src/pages/transfer.rs`: drop_world
- `vx-ui/src/pages/removal.rs`: remove_worlds
- `vx-ui/src/kit/shortcuts.rs`: is_typing
- `vx-ui/src/kit/stat.rs`: zeros
- `vx-ui/src/kit/play.rs`: crash_toast
- `vx-ui/src/kit/markdown.rs`: inline_pieces
- `vx-ui/src/kit/calls.rs`: game_event
- `vx-ui/src/u7/health.rs`: summaries_call
- `vx-ui/src/u7/settings.rs`: java_installs_done
- `vx-import/src/importers.rs`: has_review
- `vx-horizon/src/release.rs`: is_point
