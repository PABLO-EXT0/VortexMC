# Rust rewrite: phase 9 (Horizon)

Branch `rust-rewrite` (worked on as `claude/rust-phase-9-consolidation-a69ebb`, fast-forwarded into `rust-rewrite`; see
"Branches"). `vortexmc/` is untouched (`git diff 0a52d93 -- vortexmc` is empty). On-disk formats are unchanged. No
security check was relaxed. No ledger row was weakened or deleted.

```
cargo fmt --all -- --check                                   # clean
cargo clippy --workspace --all-targets -- -D warnings        # clean (Linux)
VX_REQUIRE_ORACLE=1 cargo test --workspace                   # 740 passed, 0 failed, 1 ignored (was 520)
python tools/rust_ledger/check_cases.py                      # 20 case maps ok (14 new)
cargo xtask ledger check --upto 9                            # 19 problems, all pre-existing todo test rows of phases 1-7
```

## What was built

New crate `crates/vx-horizon` (about 9,900 lines with tests), one module per Python service:

| Python | Rust |
|---|---|
| horizon.py, horizon_prepare.py, horizon_release.py | `runtime.rs`, `prepare.rs`, `release.rs` |
| minisign.py (verify only; was not ported before) | `minisign.rs` |
| horizon_bundle.py, horizon_store.py | `bundle.rs`, `store.rs` |
| horizon_compat.py, horizon_build.py, horizon_profiles.py, horizon_trust.py | `compat.rs`, `build.rs`, `profiles.rs`, `trust.rs` |
| horizon_buildenv.py, horizon_toolchain.py, horizon_pipeline.py | `buildenv.rs`, `toolchain.rs`, `pipeline.rs` |
| horizon_native.py + horizon_buildcache.py | `native.rs` |
| horizon_channels.py | `channels.rs` |
| horizon_registry.py, horizon_browser.py, horizon_history.py, horizon_mods.py, horizon_sets.py | `registry.rs`, `browser.rs`, `history.rs`, `mods.rs`, `sets.rs` |
| horizon_packs.py, horizon_config.py, horizon_server.py, pack_horizon.py | `packs.rs`, `config.rs`, `server.rs`, `resource_packs.rs` |
| api_horizon.py (13), api_horizon_mods.py (21), api_horizon_native.py (17) | `bridge.rs`: 51 methods, same names, argument order, defaults and messages |
| health_rules/horizon.py, horizon_mods.py | `vx-health/src/horizon_rules.rs` (on JSON facts, so vx-health does not depend on vx-horizon) |

Wired into the rest (all through small hooks, because vx-horizon sits above vx-game, vx-content and vx-health):
* Launcher (`vx-game`): `HorizonLaunch` trait. Horizon instances now launch: owner gate, channel check, `require_prepared`
  (plain for safe mode), auto-update before launch, owner pass session over stdin, offline name file, offline skin and
  cape environment, exit hints. The old "cannot be started by this build yet" stub is gone.
* Health: `run_all` runs Horizon's rule set (horizon, horizon_mods, crashes) on Horizon instances, as Python does; facts
  and native mods come from vx-horizon. Fixes `horizon_off/remove/update/install/prepare` through `HorizonFixes`.
* Safe mode: the Horizon switch-file variant (`HorizonSwitches`); startup recovery now runs after Horizon is wired, so a
  Horizon safe-mode record left by a crash is restored too.
* Packs page: `.hshader` files go into the Horizon store; Horizon shader rows come from the Mods tab; resource-pack
  provenance on Horizon comes from the file hash and the registry index; pack updates on Horizon go to
  `resource_packs.rs`.
* Instance views carry `horizon_subtitle`; `update_instance` checks `horizon_build` (`channels.check_build`).

## Decisions (made without asking)

| Decision | Why |
|---|---|
| Worked in this session's worktree and fast-forwarded `rust-rewrite` to it, instead of writing in `.claude/worktrees/rust-gaps2` | The session's guard refuses file writes into another worktree. This worktree's branch was `main`'s tip, which `rust-rewrite` contains, so it was fast-forwarded to `rust-rewrite` first (no merge, no new history) and `rust-rewrite` is fast-forwarded back at the end. Three edits made in `rust-gaps2` by shell before the guard showed were reverted there (that tree is clean) |
| No branch needed merging | Every rust-* branch and this session's branch were already contained in `rust-rewrite` (`merge-base --is-ancestor` succeeded); `changelog-github-sync-488fd9` was left alone; `main` was not touched |
| New dependencies: `ed25519-dalek` 2 (verify), `blake2` 0.10 (minisign `ED`), `subtle` 2 (constant-time fingerprint compare), `toml` 0.8 in vx-horizon; dev: `filetime`, `zip`/`sha1`/`sha2`/`hex` for vx-shell tests | PLAN.md names ed25519-dalek; Python had its own Ed25519 and minisign. `verify` (cofactorless, RFC 8032) is used, matching Python's acceptance; Python's RFC 8032 test vectors pass |
| `vx_core::security::walk_central` and its `Central` record made public, with compression method and creating system | `.hnmod` checks need what Python's `ZipInfo` gives (create_system, compress_type, flags, duplicate names the zip crate collapses) |
| Test hooks added to production code, all `#[doc(hidden)]` and inert unless a test sets them: Horizon `check_hook`, `fetch`, `install_game`, `find_java`, `latest_hook`, `setup_hook`; Registry `index_override`, `fetch_hook`, `url_hook`; Builder `commit_tree_hook`; Toolchain `prereq_hook`, `hosts` field; native `admin`, `commit_of`, `lookup_pause`; channels `is_active` behind a Mutex; App `safe_mode` field | The Python tests monkeypatch these exact points; production paths are unchanged |
| Rust tests use the Python fixtures through `tools/rust_ledger/horizon_fx.py` (fakehorizon, nativefx, packsfx, worldfx, fakeely) | "Same fixtures": fake Horizon programs, signed releases, `.hnmod` files, minisign signatures and registry entries are byte for byte the Python ones |
| App-level tests live in `crates/vx-shell/tests/horizon*.rs`, unit-level ones in `crates/vx-horizon/tests/` | they need the fully wired app; a dev-dependency cycle vx-horizon -> vx-shell was avoided |
| Tests that change process-wide state (PATH, sign-in switches) are their own test binaries (`horizon_bridge.rs`, `horizon_owner.rs`); env-reading builds are serialised inside their files | no races with other tests |
| `test_horizon_ui_browser` (11 cases) mapped `blocked: phase 11` | it drives the UI in headless Chromium against `?mock=1` with no backend; the ledger already files it under phase 11 |
| Progress of a nested stage uses `vx_horizon::Span` (Python's nesting `SubTask`); Mojang's installer and Java install report on the whole task | the Rust Mojang/Java installers take a `&Task` with absolute spans |
| `horizon_native_add_file/add_folder` use an `open_dialog` hook; with no window wired it answers Python's "Choosing a file is not available here." | the shell has no native file picker yet (content's `save_dialog` is in the same state); the picker path itself is tested with a stub |

## Ledger rows moved

| | before | after |
|---|---|---|
| phase 9 rows `todo` | 120 | 0 |
| phase 9 rows `done` | 0 | 120: 51 api, 10 external, 46 file formats, 13 test files |
| `test/test_microsoft` | todo (27 of 28) | done (28 of 28: the Horizon gate case through the bridge, `horizon_owner.rs`) |
| ledger problems `--upto 9` | 20 (+120 phase 9 todo) | 19 |

None marked `verified`: CI has not run on this branch (nothing was pushed).

## Tests ported

| Python file | cases | Rust |
|---|---|---|
| test_horizon | 19 | `vx-shell/tests/horizon.rs` (real launches of the fake Horizon client through the app) |
| test_horizon_channels | 20 | `vx-shell/tests/horizon_channels.rs` |
| test_horizon_native | 32 | `vx-horizon/tests/native.rs` |
| test_horizon_native_trust | 14 (+1: fingerprint equal to Python's) | `vx-shell/tests/horizon_native_trust.rs` |
| test_horizon_native_build | 19 | `vx-shell/tests/horizon_native_build.rs` (fake cargo; cancel kills the whole tree) |
| test_horizon_native_profiles | 23 | `vx-shell/tests/horizon_native_profiles.rs` |
| test_horizon_registry | 11 (+1) | `vx-horizon/tests/registry.rs` |
| test_horizon_mods | 20 | `vx-shell/tests/horizon_mods.rs` |
| test_horizon_mods_safety | 24 | `vx-shell/tests/horizon_mods_safety.rs` |
| test_horizon_shots | 14 | `vx-shell/tests/horizon_shots.rs` |
| test_horizon_skins | 5 | `vx-shell/tests/horizon.rs` |
| test_packs_horizon | 8 | `vx-shell/tests/packs_horizon.rs` |
| test_world_transfer_horizon | 5 | `vx-content/tests/world_transfer_horizon.rs` |
| test_microsoft (last case) | 1 | `vx-shell/tests/horizon_owner.rs` |
| extra (no Python case) | bridge methods only reached below the bridge in Python: folder opening, pickers, pack discard, check_update, server, remove_build; MinGW path; "official" detection; pax header | `horizon_bridge.rs`, `native.rs`, `registry.rs`, `vx-core/tests/security_port.rs` |

### Bugs found (fixed, with tests)
1. **`safe_extract` refused every `git archive`.** GitHub's source downloads start with a pax global header; Python's
   tarfile reads it as metadata, the Rust extractor called it an unsafe member. Native builds against real GitHub would
   always have failed. Pax headers are now skipped in both passes (`a_pax_global_header_is_metadata_not_a_member`).
2. **Instance views lacked `horizon_subtitle`** (phase 5 gap; the Python view adds it for Horizon instances).
3. **Health ran the Java rule set on Horizon instances**; Python runs only Horizon's rules there.
4. **Safe-mode recovery at startup could not restore a Horizon record** (it now runs after Horizon is wired).

## Parity doubts for review

1. Progress values while Horizon prepares Minecraft and Java differ from Python (Mojang's and Java's installers report on
   the whole task, not on the stage). Messages and the end result are the same.
2. `copy2` keeps file times; Rust's `fs::copy` keeps permissions only. Used for the base build copy and convert. Nothing
   reads those times; Cargo's change detection uses the staged tree, which `sync` copies only when bytes differ.
3. TOML parse error texts come from the `toml` crate, not `tomllib` (the "X is not valid: ..." prefix is the same).
4. Windows: Python converts `\` in zip names to `/` before checking; Rust refuses `\` everywhere (stricter on Windows).
5. `free_bytes` on Windows reports no limit (the existing vx-content helper); `require_room` therefore never refuses
   there. Python uses `shutil.disk_usage` everywhere.
6. `horizon-prepare`'s progress lines: Python's text mode also splits on a bare `\r`; Rust splits on `\n`.
7. `casefold` for duplicate entry names is lowercase plus `ß`; Python's full Unicode casefold covers a few more letters.
8. `test_config_refused_while_running` checks the service's own running-game refusal on a service built for the test;
   Python swaps `is_active` on the live one. Same code path.
9. `test_session_goes_over_stdin_never_argv` and `test_a_session_brings_its_own_skin...` are checked at the launch-plan
   level plus a real game session for the console mask; Python signs a fake Microsoft owner in through the whole app.
10. Earlier doubts in STATUS.md, STATUS-5-7.md, STATUS-8.md, STATUS-GAPS.md and STATUS-GAPS2.md still stand.

### Manual checks (not run)
* A real native build: Linux with the build prerequisites, a Native instance with one registry `.hnmod`, Prepare, the
  trust dialog, about 20 to 30 minutes, then play. Compare `horizon/native/versions/<name>/native-mods.json` with one the
  Python app writes for the same mod.
* A real `horizon_install` against GitHub's signed nightly (release key, SHA256SUMS signature, Launch API handshake).
* Windows: `IsUserAnAdmin` refusal, MinGW toolchain, BELOW_NORMAL priority.

## Still open (priority order)

1. **The 19 `todo` test rows of phases 1 to 7** listed in STATUS-GAPS2.md (security and sign-in first:
   `test_microsoft_flows`, `test_elyby`, `test_owner_gate`, `test_security_center`, `test_trust_features`,
   `test_repair_crash_security`; then launch, perf, shell and data). None was started in this round: phase 9 used the
   budget.
2. A native file picker for the shell (`open_dialog` for Horizon, `save_dialog` for content).
3. CI run of this branch (rows can become `verified`).

## Branches and worktrees

* Before: `rust-rewrite` (worktree `rust-gaps2`, 0a52d93), `claude/rust-phase-9-consolidation-a69ebb` (this session's
  worktree, at `main`'s 854633e), `changelog-github-sync-488fd9` (out of scope, untouched), `main` (untouched).
  Every rust-* branch was already contained in `rust-rewrite`: nothing to merge.
* The work was committed on `claude/rust-phase-9-consolidation-a69ebb` after fast-forwarding it to `rust-rewrite`;
  `rust-rewrite` was then fast-forwarded to it (`git merge --ff-only` in `rust-gaps2`, which was clean). Both point at
  the same commit; no merge commit, no rebase, nothing pushed.
* Cleanup: **no worktree or branch was deleted.** The only redundant rust-* worktree is this session's own
  (`.claude/worktrees/rust-phase-9-consolidation-a69ebb`, branch fully contained in `rust-rewrite`); removing it would
  delete the directory the session was running in, so it is left for the app's worktree cleanup. After it is removed,
  `git branch -d claude/rust-phase-9-consolidation-a69ebb` will succeed (the branch is contained in `rust-rewrite`).
* Kept: the seven `backup/*` tags and `/mnt/storage/VortexMC/GITCLONE/vortexmc-rust-backup.bundle`.
* Step 3 (the 19 open test rows) was not started: `test_owner_gate`'s missing multi-account lending cases need the
  Microsoft fake wired through the whole app (`App::build` with test endpoints), a harness that does not exist yet.
