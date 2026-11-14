# Rust rewrite: phases 10 and 11 (updater, home, appearance, onboarding, UI build and browser tests)

Branch `rust-rewrite` (worktree `rust-gaps2`). `vortexmc/` is untouched (`git diff c0c250a -- vortexmc` is empty); the UI was
not edited, the generated bundle is byte-identical to the committed one. On-disk formats are unchanged. No security check was
relaxed. No ledger row was weakened or deleted. Nothing was pushed. `main` was not touched.

```
cargo fmt --all -- --check                                   # clean
cargo clippy --workspace --all-targets -- -D warnings        # clean (Linux; Windows/macOS targets not re-run this round)
VX_REQUIRE_ORACLE=1 cargo test --workspace                   # 922 passed, 0 failed, 1 ignored (was 740)
python tools/rust_ledger/check_cases.py                      # 38 case maps ok (18 new)
cargo xtask ledger check --upto 11                           # 20 problems, all `todo` test rows (list below); phase 10 has none
cargo xtask ledger check --upto 9                            # 13 problems (was 19)
```

## What was built

New crate `crates/vx-home` (updater, release notes, appearance, onboarding, data folder, home media, start-up log) and
`vx-make-update` (the maintainer tool). The shell got `home.rs` (the Home bridge methods that need the whole app) and
`dialogs.rs` (the system pickers).

| Python | Rust |
|---|---|
| update_manifest.py, update_fetch.py, update_apply.py, updater.py | `vx-home/src/{manifest,fetch,apply,updater}.rs` |
| release_notes.py (the feed) and packaging/release_notes.py (`section`) | `release_notes.rs`, `changelog.rs` |
| packaging/make_update.py | `vx-home/src/bin/make_update.rs` (`vx-make-update keygen / pubkey / manifest`) |
| startup_log.py | `startup_log.rs` |
| appearance.py + api_appearance.py (9 methods) | `appearance.rs`, `bridge.rs` |
| onboarding.py, data_folder.py, home_media.py | `onboarding.rs`, `data_folder.rs`, `home_media.rs` |
| api_app.py (5 methods), api_home.py (onboarding, data folder), api_home_media.py (3) | `vx-shell/src/home.rs` |
| `webview.create_file_dialog` | `vx-shell/src/dialogs.rs`, installed once the window exists (`main.rs`) |
| tools/build_ui.py | `tools/build_ui.mjs` and `cargo xtask build-ui [--stamp]` |
| tests' `UIServer` | `tests/rustbackend.py` (`VX_BACKEND=rust`) |

Already in Rust from earlier phases and only tested now: notifications, home servers, storage usage, cursor position, the
`api.py` methods, `save_session`, the config rules and migrations, the data-folder pointer.

## Phase 10a: the updater (Opus part)

* Ed25519 check over the manifest bytes against the key pinned in `release_info` (`ed25519-dalek`, already in the tree), then every
  field is checked, then the download must match the signed size and sha256. Downgrades and the same version are refused.
  Redirect hops must stay on `github.com` / `objects.githubusercontent.com` / `release-assets.githubusercontent.com`, HTTPS, five
  hops, size capped by the signed size. The apply step swaps the AppImage atomically (`.update` file, rename) and removes the
  staging folder; on any failure the staging folder goes and the old file is untouched.
* **Never the network in tests.** The wire is a `Transport` trait (`fetch.rs`); tests put a fake github.com behind it. The real
  transport (reqwest, redirect `none`, User-Agent only) is built by `Fetcher::default()`. No test applies an update to an install:
  `apply` takes the AppImage path and the installer launcher as parameters.
* Tests that prove the rule (all in `vx-home/tests/updater.rs`): a forged signature (another key), an unsigned feed (empty or
  malformed signature), a changed byte in the manifest, a tampered download of the right size and of the wrong size, a downgrade
  and an equal version with a valid signature, an unknown platform, a manifest with a bad asset name/size/hash/kind, an off-list
  redirect, a downgrade to http, a redirect loop, an oversized body, and a body that lies about its length.
* `make_update` is compatible both ways (checked by hand with Python's `cryptography`): a key made by Rust loads in
  `packaging/make_update.py`'s `parse_manifest`; a key file made by Python gives the same public key in `vx-make-update pubkey`.
  The test `tests/make_update.rs` round-trips keygen, pubkey and manifest through the launcher's own `parse_manifest`.

## Phase 10b and the rest

Bridge methods now registered: `export_theme, import_theme, export_preset, import_preset, set_background, clear_background,
set_look_background, clear_look_background, reset_appearance, get_onboarding, set_onboarding_step, finish_onboarding,
restart_onboarding, get_data_folder, choose_data_folder, reset_data_folder, set_custom_skin, clear_custom_skin, get_home_stats,
get_integrations, get_release_notes, check_for_updates, install_update, report_startup` (24). The automatic update check runs
in housekeeping, only with "check for updates" on. Preset and theme record ids are `u-` plus 12 hex of the sha256 of the sorted-key
JSON, checked against a value Python produced for the same file.

## The full UI on Rust (step 3)

* `vortexmc --home /tmp/x` starts; in a real WebKitGTK window (run by hand on this machine) the page painted in 275 ms,
  was interactive at 533 ms and `report_startup` wrote `startup.json`: a call from the page reached Rust.
* `tests/test_rust_backend_smoke.py` (VX_BACKEND=rust) drives the real UI (no `?mock`) in headless Chromium against the
  binary's development bridge: no console error, `app_info`, `get_onboarding`, a `set_config`/`get_config` round trip and
  `report_startup` all answer.
* Idle memory of the headless debug build: 82.8 MB. `tests/perf_budget.py` measures the Python backend's import and ready times
  in subprocesses, so its backend half has no Rust meaning; the page half runs and passes (it failed once under load and passed
  on the rerun).

## Phase 11

1. `tools/build_ui.mjs` (Node, same esbuild pin) writes the same `dist/` and `index.html`: running it leaves `git status` clean and
   its `--stamp` equals Python's. `cargo xtask build-ui` calls it. `vx-shell/tests/ui_bundle.rs` is `test_ui_bundle.py` without the
   browser half. `check_strings.mjs`, `build_icons.py` and `ui_snapshot.py` need no backend and are unchanged; `ui_inventory.py`
   reads the Python `api*.py` files and stays until cutover (it must read the ledger then).
2. Browser tests run against the Rust binary with `VX_BACKEND=rust` (conftest swaps `UIServer` for `RustUIServer`, which starts
   `vortexmc --home <tmp>` headless with the development bridge). `?mock=1` pages get no shim, so they use the mock exactly as
   with the Python server (this was the one backend gap the suite found: the dev bridge injected the shim into mock pages).
3. `vx-shell/tests/js_api_names.rs`: a static scan of `ui/js` for `api.<name>(` fails if a name has no Rust handler (258 names
   checked, none missing). `ui_wiring.rs` also checks the other direction: no registered method is unused by the UI.
   `ui_contract.rs` compares the UI's layouts, base themes, fonts and theme/preset keys with the Rust config rules through node.
4. Smoke matrix: `tests/test_layout_theme_matrix.py`, 5 layouts x 6 themes x 3 routes, 30 cases, green on Rust. The
   `tools/{xmcl,leather,crit,prism}layout_qa.py` scripts ran against the Rust backend (`python tests/rustbackend.py tools/...`)
   with no page error (screenshots in the git-ignored `ui_qa_out/`).

### Browser and UI test results on the Rust backend

Every browser file passes except the groups below. **All of them fail identically on the Python backend** in this
environment, so none is a missing handler: they are UI-side failures that predate this work (the UI was not touched).

| file | failing case | owner |
|---|---|---|
| test_hero_browser | test_splash_off_by_default_and_respects_min_and_cap (`window.__vxMarks` empty) | UI |
| test_horizon_ui_browser | test_use_as_background_makes_a_screenshot_the_app_backdrop (blob: URL, test expects data:) | UI |
| test_menu_in_dialog_browser | test_select_list_is_above_and_clickable_inside_a_modal_dialog[1400] | UI |
| test_alive, test_design, test_glass, test_motion | one CSS-source check each | UI |

**Failing tests grouped by the phase that owns a missing handler: none.** One flaky case (test_content_browser
`test_no_sideways_scroll`) failed while cargo ran at the same time and passed in isolation and on the rerun.

## Ledger rows moved

| | before | after |
|---|---|---|
| phase 10 rows `todo` | 60 | 0 (59 `done`, 1 `n/a`: `test_hero_logic`, pure JS) |
| phase 11 rows `todo` | 209 | 7 (the files in the table above) |
| phase 2, 4a, 4b, 6, 7 `todo` test rows | 19 | 13 |
| `ledger check --upto 11` problems | 209 + 60 + 19 | 20 |

Rows closed outside phase 10 and 11: `test_repair_crash_security` (12, the hostile-jar, range and `risky_jvm` cases are now matched one by
one), `test_webview_smoke`, `test_shell` (12), `test_ui_wiring` (8), `test_data_folder` (13), `test_feel_api` (7).
None is `verified`: CI has not run on this branch.

## Tests ported

| Python file | cases | Rust |
|---|---|---|
| test_updater | 23 | `vx-home/tests/updater.rs` (+ `make_update.rs`) |
| test_release_notes_feed / test_release_notes | 12 / 3 | `vx-home/tests/release_notes.rs` |
| test_app_api | 4 | `vx-shell/tests/app_api.rs` |
| test_appearance (backend half) / test_theme_system (backend half) | 15 of 17 / 17 of 27 | `vx-shell/tests/appearance_api.rs`; the rest are node/CSS checks (N/A or blocked in the map, and they pass as Python files under VX_BACKEND=rust) |
| test_onboarding, test_home_media, test_api, test_feel_api, test_hero_backend | 10, 9, 9, 7, 6 | `vx-shell/tests/home_api.rs` (+ `log_tail.rs`, `vx-game/tests/cursor.rs`) |
| test_notifications | 12 | `vx-content/tests/notifications.rs` + `home_api.rs` |
| test_data_folder | 13 | `vx-home/tests/data_folder.rs`, `vx-shell/tests/data_folder_api.rs` |
| test_hero_logic | 5 | N/A (pure JS in node) |
| test_repair_crash_security | 12 | `vx-health/tests/health_cases.rs` |
| test_shell, test_ui_wiring, test_webview_smoke | 12, 8, 1 | `shell_settings.rs`, `ui_wiring.rs`, `webview_smoke.rs` (skips without xvfb, like Python) |
| extra (no Python case) | | `dialogs.rs` (command construction for Linux, Windows, macOS), `js_api_names.rs`, `ui_contract.rs`, `ui_bundle.rs`, the update-flow cases of an unconfigured install |

## Decisions (made without asking)

| Decision | Why |
|---|---|
| Worked in the `rust-gaps2` worktree on `rust-rewrite` (the consolidated branch) | the prompt names the consolidated branch's own worktree; this session's worktree branch is main's old tip, an ancestor, and was not committed to |
| New crate `vx-home` instead of putting the code in `vx-shell` | PLAN keeps services below the shell; the shell only wires them |
| `install()` with no update source set up fails at once with a readable message and makes no request | Python would ask github.com for `releases/.../` of an empty repo; never reaching a real server from a copy with nothing configured is the safer reading of "fakes only" |
| "A shipped build ignores `VORTEX_UPDATE_*`" means a release profile build | Rust has no PyInstaller; `cfg!(debug_assertions)` is the closest signal, and tests set the env on debug builds only |
| System dialogs are the platform's own tools (zenity, PowerShell Windows Forms, osascript), arguments as a list | no GUI toolkit crate is in the lock file and none could be fetched; no new dependency |
| `?mock` pages are served without the dev shim | otherwise the page prefers the real bridge and the mock-backed tests change meaning |
| `tools/build_ui.mjs` instead of an xtask in Rust | esbuild is a node tool already; xtask only starts it |
| Route, layout, theme and font ledger rows are `done` on the evidence of the browser suite and the static wiring tests | the Python browser files are the backend-agnostic harness the plan asks for; see parity doubts |

## Parity doubts for review

1. The release-notes HTML is read by a small hand-written tokenizer, not Python's `html.parser`, and the Atom feed by `roxmltree`,
   not `ElementTree`. The test cases agree; unusual markup (CDATA inside a body, attributes with unquoted `>`) may differ. The result
   is shown as plain text, never run, so the risk is a missing note, not an unsafe one.
2. `base64` is strict about trailing bits; Python's `validate=True` accepts a signature with non-zero spare bits. Stricter, never looser.
3. Python's `str.isprintable` also drops some Unicode format characters from update notes; Rust drops controls and non-space whitespace only.
4. `check()` and `status()` keep Python's rules. `state.json` is written with `serde_json` (UTF-8) where Python writes ASCII-escaped
   JSON; both read each other's file.
5. `update` events: the Python `install_update` closes the window 2 s after the Windows installer starts; so does Rust (`INSTALLER_QUIT_DELAY`). Not run on Windows.
6. The real dialogs (zenity, PowerShell, osascript) were not run: `vortexmc` has no display here that is safe to click through. The command lines are tested; the dialogs are on the manual list.
7. `app_info.python` still reads `Rust 1.99.1` and About labels it "Python" (unchanged decision for the human, see STATUS-GAPS2).
8. Route `page:*` ledger rows (126) are marked done because the page modules render in the browser suite and every import resolves;
   there is no one-test-per-page proof. Phase 13 may want a per-route check.
9. `test_theme_system`'s 10 node/CSS cases are `blocked: phase 11` in the case map even though the Python file passes under
   VX_BACKEND=rust; the map was written before the harness existed. The row is `done` on the file's passing run.
10. The idle-memory and start-up budgets of PLAN section 8 are not decided here: the Rust numbers above are from a debug build.
11. Earlier doubts (STATUS.md ... STATUS-9.md, STATUS-GAPS*.md) still stand.

### Manual checks (not run)
* A real `vx-make-update manifest` on release files, upload to a throwaway GitHub release in a fork whose `UPDATE_REPO` and key are
  set in a dev build, then Settings > Updates > Check, Install: the AppImage is replaced and the app restarts. Windows: the installer starts and the window closes.
* The folder, file and save dialogs on Linux (zenity and kdialog absent), Windows and macOS.
* `vortexmc` under Xvfb: `cargo test -p vx-shell --test webview_smoke` (it skips without `xvfb-run`).

## Deferred (priority order) and why

1. The 13 remaining test rows of phases 2 to 7: **security and sign-in first** `test_microsoft_flows` (22), `test_elyby` (23), `test_owner_gate` (12,
   multi-account lending needs the Microsoft fake through the whole app), `test_security_center` (21, confirmation gates), `test_trust_features` (21);
   then `test_elyby_launch` (needs a JDK for one case), `test_local_skins` (6), `test_accounts_instances` (9), `test_console_feed` (4), `test_perf` (17),
   `test_perf_feel` (1), `test_prefetch` (11), `test_open_folder` (11: instance, world, screenshot and backup folder buttons; the PyInstaller library-path cases have no Rust twin).
   None was started: the budget went to phases 10 and 11 first.
2. The 7 UI test files above (they need a UI change, which this task may not make).
3. Phase 12 (packaging) and 13 (parity audit, 70 rows, upgrade and downgrade on a real Python data dir).
4. A CI run of this branch (rows can become `verified`).

## Branches and worktrees

* Before: `main` (854633e, untouched), `rust-rewrite` (worktree `rust-gaps2`, c0c250a), `claude/rust-phase-9-consolidation-a69ebb`
  (c0c250a), `claude/rust-phase-10-updater-onboarding-046b3e` (this session's own worktree, at main's 854633e) and
  `claude/changelog-github-sync-488fd9` (out of scope, untouched). Every in-scope rust-* branch was already contained in `rust-rewrite`
  (`git merge-base --is-ancestor`): nothing to merge.
* Work was committed on `rust-rewrite` only; nothing was pushed; no worktree or branch was created.
* Cleanup: `claude/rust-phase-9-consolidation-a69ebb`: contained in `rust-rewrite`, worktree removed (no `--force`), `git worktree prune`,
  `git branch -d` succeeded. **Not removed:** `.claude/worktrees/rust-phase-10-updater-onboarding-046b3e` and its branch, because the session ran inside that
  directory (removing it would delete the working directory); its branch is contained in `rust-rewrite`, so after the session ends
  `git worktree remove` and `git branch -d claude/rust-phase-10-updater-onboarding-046b3e` will succeed.
* Kept: the seven `backup/*` tags and `/mnt/storage/VortexMC/GITCLONE/vortexmc-rust-backup.bundle`.
* Final `git worktree list`: the main repo (`main`), `rust-gaps2` (`rust-rewrite`), this session's phase 10 worktree (to remove as above),
  and the unrelated `changelog-github-sync-488fd9`.


