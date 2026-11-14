# Cutover report (phase 13)

**Verdict: NOT READY. Do not remove the Python tree.** The ledger gate fails and several audit steps cannot run yet.

Base: `claude/rust-packaging-ci-2a55fd` (5ec3b49, phase 12), fast-forwarded into this branch. Date: 2026-11-14.

## 1. Ledger

`cargo xtask ledger check`: **FAILED, 91 problems.**

| kind | todo | done | verified | n/a |
|---|---|---|---|---|
| doc | 53 | 0 | 0 | 0 |
| file_format | 15 | 168 | 0 | 0 |
| test | 22 | 111 | 5 | 2 |
| external | 1 | 73 | 0 | 1 |
| all others | 0 | all | 0 | 0-1 |

Unported test files (22), the security and sign-in ones first:
`test_microsoft_flows`, `test_owner_gate`, `test_security_center`, `test_trust_features`, `test_elyby`, `test_elyby_launch`,
`test_local_skins`, `test_accounts_instances`, `test_console_feed`, `test_open_folder`, `test_prefetch`, `test_perf`, `test_perf_feel`,
`test_build_rechecks`, `test_packaging`, `test_alive`, `test_design`, `test_glass`, `test_hero_browser`, `test_horizon_ui_browser`,
`test_menu_in_dialog_browser`, `test_motion`.

Open file formats: `pack_formats`, `pack_install`, `pack_meta`, `pack_presets`, `pack_scan` rows.

Sampling: only 5 rows are `verified`, so a 15% sample per kind is at most one row. It is not meaningful until CI marks rows verified. Not done.

`cargo test --workspace --no-fail-fast`: 457 passed, 0 failed (Linux, debug).

## 2. Golden diff

Not run. `tests/golden_bridge/` holds 232 stored recordings against 258 api rows. No recorder exists that sends fresh inputs to
both backends and diffs the replies. It must be built first.

## 3. Customizability sweep (PLAN section 4)

Not run.

## 4. Upgrade and downgrade

Not run. No real Python-era data folder fixture (Microsoft, offline and Ely.by accounts, Horizon, trash, pending downloads, old config version) is in the repo.

## 5. Security

`unsafe` outside tests, all reviewed:
- `vx-core/src/proc.rs` `killpg`, `vx-content` `statvfs`/`fcntl`, `vx-horizon/buildenv.rs` `geteuid`/`IsUserAnAdmin`,
  `vx-game/cursor_pos.rs`, `vx-shell/tray_win.rs`, `vx-shell/discord_ipc.rs` `PeekNamedPipe`: these are narrow FFI calls with valid pointers. OK.
- **Finding:** `vx-game/src/launch/gameproc.rs:331-334` sends `killpg(pid, 9)` STOP_WAIT after `killpg(pid, 15)`. If the game
  exited and its pid was reused in between, another process group can be killed. With `pid == 0`, `killpg(0, …)` signals the launcher's own group. Guard against both before cutover.
- Minor: `vx-core/src/security.rs:858` `getpwuid` is not thread-safe. It is used as a fallback only.

Not done: the 30 process spawn sites, file writes outside the data folder, the hostile corpora, redaction vectors and allowlist and signature tests as a separate run
(they are part of the passing workspace suite, but not re-audited).

## 6. Perf

Not run on a release build. Earlier numbers (STATUS-10-11) are from debug builds. Budgets from PLAN section 8 are still undecided.

## N/A tests

As recorded in the ledger (2 test rows, 1 external, 1 platform). Not re-checked.

## Known differences

See the "Parity doubts" sections of STATUS*.md, which still stand. Also see the gameproc finding above.

## Rollback

Nothing has been removed. The Python tree remains the shipped app. Rollback means not merging the Rust packaging branch. The `backup/*` tags and
`vortexmc-rust-backup.bundle` are kept.

## To reach cutover

1. Port the 22 test files (security first) and the 15 pack file formats. Write the 53 doc rows.
2. Run CI so rows become `verified`, then take the 15% sample.
3. Build the dual-backend golden recorder and run it.
4. Run the customizability sweep and the upgrade/downgrade test on real Python data folders.
5. Fix the gameproc kill race. Review spawns and outside-data-folder writes.
6. Run release-build perf against the budgets.
7. Re-issue this report for human approval. Remove Python only after that, in its own commit.
