# Rust rewrite: gap closing, round 2 (phases 1 to 8)

Branch `claude/rust-gaps-9-prep`, cut from `claude/rust-gaps-1-8`. Nothing in `vortexmc/` changed (`git diff claude/rust-gaps-1-8 -- vortexmc` is empty).
Phase 9 was not started. On-disk formats are unchanged. No security check was relaxed. No ledger row was weakened or deleted.
Python-side tooling changed in one place only: `tools/rust_ledger/fake_ctl.py` got a `stop` op (the network goes away, like `msa.stop()`).

```
cargo fmt --all -- --check                                   # clean
cargo clippy --workspace --all-targets -- -D warnings        # clean on Linux, x86_64-pc-windows-gnu and aarch64-apple-darwin
VX_REQUIRE_ORACLE=1 cargo test --workspace                   # 520 passed, 0 failed, 1 ignored (the throughput benchmark)
python tools/rust_ledger/check_cases.py                      # case maps of the six ported files agree with the Python files
cargo xtask ledger check --upto 8                            # STILL FAILS: 20 problems, all `todo` test rows (list below)
cargo xtask ledger report
```

The goal "ledger check passes with zero problems" was **not reached**. It went from 52 problems to 20. Everything left is a Python test file that is
only partly ported. I ran out of budget before the rest; they are listed in priority order at the end, each with what is missing.

## Decisions (made without asking)

| Decision | Why |
|---|---|
| Per-case map: `docs/rust-rewrite/cases/<python file>.json` (Python test name → Rust test, `na: reason` or `blocked: phase N: reason`), checked by `tools/rust_ledger/check_cases.py` (also a CI step) | "Done only when every Python case has a Rust test" needs a machine check, not a note. The script fails if a Python test is unmapped, a mapped Python test is gone, or a mapped Rust fn does not exist |
| A file with one case that needs phase 9, 10 or 11 stays `todo` with that case named in the ledger notes (`test_microsoft`) | The statuses are `todo/done/verified/n/a/disputed`; there is no per-case lock. Marking it done would hide a missing case |
| `cargo xtask ledger mark` got `--notes TEXT` | rows need a reason in their notes; the tool could not set one |
| Cross-compiling without root: official `rustup` 1.99.1 in `/tmp` (scratch, no system change) with `x86_64-pc-windows-gnu` and `aarch64-apple-darwin`; C build scripts (sqlite, ring) pointed at `true` as compiler (`CC_<target>=true AR_<target>=true`) | Arch's own rustc rejects the official std ("compiled by an incompatible rustc"), and there is no mingw or Apple SDK. `cargo check` does not link, so only compilation is checked, which is all it claims |
| Platform rows are `done` with the note "compiled only, not run on target OS"; none is `verified` | as instructed |
| The tray starts and stops from the `launcher.tray` setting through the same config hook that presence uses (`app::apply_tray`) | same rule as `AppServices.apply_config` |
| New CI file `.github/workflows/rust.yml` (the repo only had `build.yml`, the Python release build) | Linux runs the whole gate; Windows and macOS runners compile everything and run `vx-shell`, `vx-core` and `vx-game` tests |
| Test hooks added to production code, all `#[doc(hidden)]` and inert unless a test calls them: `net::set_no_retry_for_tests`, `LaunchServices::new_with`, `Launcher::adopt_session`, `JavaManager.candidates`, `loaders::install::sidecar_sha1` and `Skins::texture` made `pub` | tests must never reach the real Mojang, Adoptium or Microsoft sites, and need a fake game or a missing Java. Production paths are unchanged |

## Step 0: numbers reconciled

The first draft of `STATUS-GAPS.md` said 29 and then 27 test rows. The ledger said, before any change in this round:
**52 problems = 25 `todo` test rows (phase 1 to 7) + 3 other `todo` rows + 24 `disputed` platform rows.**
The 3 other rows were `api/open_microsoft_login`, `api/restart_app` and `external/endpoint:https://modrinth.com/{PAGE_TYPE`. `STATUS-GAPS.md` now says so.

## Rows moved

| | before | after |
|---|---|---|
| ledger problems (`--upto 8`) | 52 | 20 |
| `disputed` (platform) | 24 | 0 |
| `todo` non-test rows | 3 | 0 |
| `todo` test rows ≤ phase 8 | 25 | 20 |
| `done` → `verified` | 0 | 5 test rows: `test_hardening`, `test_hardening_runtime`, `test_launch`, `test_mojang`, `test_health` (full CI-style run, `VX_REQUIRE_ORACLE=1`) |
| platform rows `disputed` → `done` ("compiled only, not run on target OS") | 0 | 24 (`tray_win.*` 11, `taskbar_win.*` 9, `taskbar_mac.*` 4) |
| other rows `todo` → `done` | | `api/open_microsoft_login`, `api/restart_app`, the Modrinth page endpoint |

`test_microsoft` is not counted as moved: 27 of 28 cases are ported, the 28th is phase 9 (see below).

## Step 1: tests ported (per file)

Every case of the files below has a Rust test (also compared with Python wherever the behaviour is deterministic). The map is in `docs/rust-rewrite/cases/`.

| Python file | cases | result |
|---|---|---|
| `test_hardening` | 30 | all mapped. New: the exact URL lists of the Python host tests (`vx-net/tests/hardening_hosts.rs`, compared with Python's `url_checks`), trailing-newline id, damaged instance comes back, odd instance values, the `health.db.bad-*` quarantine is now asserted |
| `test_hardening_runtime` | 16 | all mapped. New: forced stop of a process that ignores TERM, step isolation of startup housekeeping, tmp sweep, console export redaction (token, home folder, account name), `Launcher::shutdown`, 1970-dated files in backups, damaged health cache through `app_info`, User-Agent, installer without checksum, plain Maven metadata, CurseForge files never bundled |
| `test_launch` | 14 | all mapped. The six command cases now use the Python test's own fixtures and are compared with Python's `build_command`. Launcher-level cases run with a fake `java` script instead of a JDK: crash, stop, network failure, no account, java path that does not run, missing Java → managed install failure, second launch from the shared cache, health gate, delete guard (`vx-content/tests/delete_guard.rs`), signed-in account in argv |
| `test_mojang` | 14 | all 14, same fixtures (new file `vx-game/tests/mojang.rs`), including the legacy natives and native extraction cases that were missing |
| `test_health` | 27 | all mapped. New file `vx-health/tests/health_cases.rs` (20 tests on real jars with the Python jars), crash streak, fixes with undo and bad requests and "game running" |
| `test_microsoft` | 30 | 27 ported (`vx-game/tests/accounts.rs`: refusal messages, slow_down, cancel, rotation, dead refresh, game_auth offline, owner pass fields, offline last answer, skins requests, bad skins, expired token retry, MBI_SSL route, vault chunks). **Blocked, phase 9: `test_gate_blocks_without_an_owner`** (Horizon bridge methods). Row stays `todo` |

Also: `repair` rechecks test (`test_repair_rechecks`, was about 20 s) now takes 0.2 s: Mojang is pointed at a closed local port and a no-retry hook is set. It used to wait for a real connect timeout against the real Mojang servers when a machine was online. Production behaviour is unchanged.

### Bugs found in Rust (both fixed, with regression tests)
1. **Startup tmp sweep was missing.** Python's `GameServices.sweep_tmp` deletes `content-`, `modpack-`, `import-`, `restore-`, `backup-`, `horizon-` leftovers older than a day; Rust only swept `modpack-*.zip`. Now `vx_content::services::sweep_tmp`, run from `maintain` (test `old_leftovers_in_tmp_are_swept_and_new_work_is_not`).
2. **Startup housekeeping steps were not isolated.** One panicking step skipped the rest. Each step now runs through `tasks::housekeeping_step` (test `a_failing_housekeeping_step_never_skips_the_next_one`).

No other parity bug appeared in about 110 new tests; every comparison with Python agreed.

## Step 2: platform rows

* `cargo check` and `cargo clippy --workspace --all-targets -D warnings` pass for `x86_64-pc-windows-gnu` and `aarch64-apple-darwin` (the Windows target also exposed three Windows-only unused items in test code; fixed).
* The Win32 tray is wired behind `cfg(windows)`: `App.tray`, started and stopped by the `launcher.tray` setting (`app::apply_tray`), stopped at exit. close_to_tray and minimize_on_launch already followed `tray.active()`.
* `taskbar::window_progress` is the pure state mapping behind the window progress bar (Windows taskbar, macOS dock).
* Pure-logic tests that run on Linux: `vx-shell/tests/platform.rs` (tray start/stop state machine, a tray that cannot start, null tray, menu labels, progress mapping and clamping, window taskbar attach/forward/stop, `restart_app`).
* CI: `.github/workflows/rust.yml`. The repo had no Rust CI; this is new and minimal. It has not run yet (no push was made).

### Manual checklist: Windows (nothing below has been run)
1. Settings → Launcher → Tray on: an icon appears in the notification area with the VortexMC icon and the tip "VortexMC". Off: it disappears at once.
2. Left click opens the window; right click shows Open VortexMC, Play <last instance>, a separator and Quit. Labels with `&` show it literally.
3. Close to tray on: the close button hides the window to the tray; Quit really exits. With tray off the close button quits.
4. Minimize on launch: starting a game hides the window to the tray (tray on) or minimizes (tray off); it comes back when the game ends.
5. Restart Explorer (`taskkill /f /im explorer.exe`, start it again): the icon comes back.
6. Taskbar button shows progress while a download runs, green→red on a failed task, nothing when idle; the title shows the task.
7. `vortexmc://` links open the launcher; Discord presence connects over the named pipe; the cursor-position read works (Windows `GetCursorPos`).
8. Keychain: the two checks in "Keychain interop" below with Windows Credential Manager.

### Manual checklist: macOS (nothing below has been run)
1. The dock icon shows progress while a download runs and clears afterwards (Python's own macOS taskbar is a stub, so this is new behaviour from tao).
2. No tray icon is expected (Python had none on macOS either); close quits.
3. Window controls, minimize on launch, `open` for folders and links.

## Step 3: leftovers

* **Fast-mode bridge against the fake Modrinth.** The service-level catalog and install are tested against the Python fake Modrinth (`vx-health/tests/fast_mode.rs`, previous round). I did **not** add a bridge-level test (`fast_mode_catalog` through the registry) this round: it needs the whole `HealthServices` wiring around the world fixture. A live Modrinth call was not run.
* **Forge/NeoForge installer.** Tested only with a fake installer jar and a fake `java` script (no JDK, no network). Manual check: on a machine with Java 17 or 21 install Forge and NeoForge for one Minecraft version each from the app, launch each once, and compare `libraries/` and `versions/<id>/<id>.json` with the same install made by the Python app on a copy of the data folder.
* **Keychain interop** (manual, unchanged from `STATUS-GAPS.md`): 1. sign in with Microsoft and Ely.by on the Python app, close it; 2. start the Rust app on the same data folder: both accounts signed in, no prompt; 3. launch online with each; 4. sign out in Rust, start Python: it asks to sign in; 5. sign in with Rust, open Python: works without a new sign-in; 6. `secret-tool search service vortexmc` shows one item per account and no extra `target` attribute.
* **`app_info.python`** still holds `Rust 1.99.1` and the About page still labels it "Python". **Decision for the human**: change the label (a UI change, phase 11) or keep a Python-looking value until cutover. The UI was not touched.

## Still open: 20 `todo` test rows, in priority order

What is missing is taken from the ledger notes, which are unchanged for these rows. None of them was started in this round.

1. **Security and sign-in (do first):** `test_microsoft_flows` (22: error kinds are ported, the MBI_SSL route and the Ely/targeted sign-in cases are not matched), `test_elyby` (23), `test_owner_gate` (12, multi-account lending cases), `test_security_center` (21, confirmation gates and external-URL confirmation), `test_trust_features` (21, provenance drift, instance-zip review cases not matched one by one; Horizon safe mode is phase 9), `test_repair_crash_security` (12, risky_jvm/safe_join/open_jar/ranges not matched one by one).
2. **Launch:** `test_elyby_launch` (17: the real-JVM agent test needs a JDK, the pinned-jar download needs the GitHub release: both can only be N/A with a reason or run in a JDK CI job), `test_console_feed` (4; the UI-side cases are phase 11), `test_local_skins` (6).
3. **Perf:** `test_perf` (17: Perf refusals while running or on Horizon, `create_fast_instance` end to end), `test_perf_feel` (1, timing, needs prefetch wired to content), `test_prefetch` (11: warm-the-real-page and instance-update targets).
4. **Shell and data:** `test_shell` (12), `test_open_folder` (11: instance/world/screenshot/backup folder buttons), `test_data_folder` (13: bridge cases are phase 10), `test_accounts_instances` (9), `test_feel_api` (7: bridge cases are phase 10), `test_ui_wiring` (8: JS parse and size checks stay phase 11), `test_webview_smoke` (1, manual).
5. **`test_microsoft`**: 1 case, phase 9 (above).

Cases that belong to a phase that is not ported (9, 10, 11) are named inside the notes of their row and in the case maps; they are not marked done.

## Parity doubts for review

1. `safe_mode.recover_all` runs while the app is built (before the window), Python runs it as the first housekeeping step. The result is the same, the order differs slightly.
2. The Rust `SkinRouter` also serves offline profiles locally (a phase 4 feature); Python's `test_skins_are_for_microsoft_accounts` swaps in the Microsoft-only `Skins`, so the Rust test calls `skins.remote` directly.
3. The MS tests share process-wide environment variables (client id, scope, owner gate), so they run one at a time behind a mutex (`accounts.rs`, 17 s). A test that forgets the lock could race.
4. `test_changing_minecraft_version_or_loader_invalidates` ends in `... or True` in Python; the Rust port asserts only that the check runs. Not a stronger or weaker claim than Python's.
5. The `test_console_export_is_redacted` case runs through a fake `java` printing the sensitive line, not through a hand-made session as in Python (same code path: `export_console`).
6. The earlier doubts of STATUS.md, STATUS-5-7.md, STATUS-8.md and STATUS-GAPS.md still stand.
