
## Orchestrator, 2026-11-21 14:20
- Owner saw a build running for ~4 h. Cause: two slots ran 3 vx-ui rustc (~13 GB) with ~0.7 GB RAM free and ~21 GB swap in use, so every compile thrashed. Went back to ONE cargo slot in `/tmp/claude-1000/cb.sh` (still no memory cap, still unlimited otherwise): one 10 GB compile at full speed beats three in swap.

## Orchestrator, 2026-11-21 15:20
- Owner said new builds must slow down because the VM starts in 10 min. `cb.sh`: 8 jobs, one slot, a new cargo starts only when 10 GB RAM is available (waits otherwise). Builds already running are left alone. Reverts the "unlimited" setting until the owner says otherwise.

## Orchestrator, 2026-11-21 15:50
- Owner starting the VM: `cb.sh` tightened to 4 jobs, a new cargo starts only with 12 GB RAM available. Running builds untouched. Sessions told (queued) to batch edits and build once per pass.

## Orchestrator, 2026-11-21 16:05
- VM is open (about 7 GB free). `cb.sh`: new cargo starts with 6 GB available and runs under MemoryHigh=7G, 4 jobs, one slot. Expect slower vx-ui compiles (an earlier 5 GB cap took hours, 7 GB should be milder; revisit if a build exceeds ~40 min).

## Orchestrator, 2026-11-21 19:15
- Owner asked me to run the build queue. `cb.sh` is now a broker: strict FIFO tickets in `/tmp/claude-1000/queue`, one build at a time (4 jobs, 6 GB free to start, MemoryHigh 7G), duplicate (same worktree + same args) refused with exit 3, and build/check/clippy/test skipped as "NOT NEEDED" when no .rs/.slint/.toml/Cargo.lock changed since the last successful identical run (stamps in `/tmp/claude-1000/stamp`, `CB_FORCE=1` overrides). `qstat.sh` shows the queue. Old waiters started under the previous script are left to run (a repeat is a cargo no-op). Backup: `cb.sh.bak`. All four working sessions informed.

## Orchestrator, 2026-11-21 20:40
- Owner: sessions rebuilt for single tweaks (e.g. X4 moved one icon). Broker now refuses the same build/check/clippy/test command for a worktree within 45 min of its last success ("TOO SOON", exit 4; `CB_FORCE=1` after asking the orchestrator). Sessions told: batch every remaining difference into one build; if 1-2 tiny tweaks remain, log them as residual and merge. Backup `cb.sh.bak2`. Already-queued builds left in place.

## Orchestrator, 2026-11-22 00:30
- Owner: VM is off, take over. `cb.sh` back to full speed: 24 jobs, no MemoryHigh cap, up to 2 builds at once (first starts with 10 GB available, second with 11 GB; the box has 23 GB total so the second only runs when memory really allows). Broker rules stay: FIFO, duplicate refusal, NOT NEEDED, 45 min TOO SOON. Backup `cb.sh.bak3`. Builds already running keep their old limits. XMCL X4 merged as 268d909.

## Orchestrator, 2026-11-22 01:00
- X4 reported the shared tree had `claude/youthful-franklin-37930f` checked out (switched at 00:55, by an unknown session; the tree held only 4 untracked old shots, no conflicts). Re-checked out `claude/vortexmc-native-ui-port-840932` at 268d909 (X4 merge). Risk: any session that merged between 00:55 and now may have committed onto the wrong branch; checking below.

## Orchestrator, 2026-11-22 05:50
- All of P7 (bf76006), R2 (d748272), C5 (65e5fd2), R2b real-window sweep (d40e11d) merged; queue empty. P7 reported its post-merge `cargo test -p vx-ui` was OOM-killed twice (VM was on), so I am running the head verification myself: `cargo test --profile fastrel -p vx-ui` and `cargo build --release -p vx-shell` (for `uiram`), logs in /tmp/claude-1000/head-test.log and head-release.log.
- Planned next sessions (could not start them from this turn, needs a normal turn): R2c (HiDPI 150%, keyboard-only, long lists, Prism Home chips, mod-name truncation, XMCL settings scroll, Crit double modal) and C6 (Crit Import page, Capes/My-skins states, P7/C5 larger residuals).

## Orchestrator, 2026-11-22 09:55
- B1's fastrel build was killed by systemd-oomd (exit 137) with two builds running at once on a 23 GB box. `cb.sh` back to ONE build at a time (rank <= 1, one slot; still 24 jobs, no cap). Backup `cb.sh.bak4`. Sessions told to resubmit after an exit 137; a failed build leaves no stamp so TOO SOON does not apply.

## Orchestrator, 2026-11-22 10:45
- Owner left the machine to me. Queue showed 8 waiting and no compile because c6's `xtask uishot` (it only runs the app) held the single build slot. `cb.sh`: `xtask` and `run` commands now use their own slot 2 (start when 8 GB is available, no FIFO), builds keep slot 1 (FIFO, one at a time, 24 jobs, no cap). Parallel compiles stay off: two vx-ui builds on 23 GB RAM caused systemd-oomd kills (B1, ram-fix). Backup `cb.sh.bak5`.

## Orchestrator, 2026-11-22 11:30
- Owner order: kill the whole build queue and stop building for UI work, use a live preview. Done: queue and all cargo/rustc killed; `cb.sh` refuses build/test/clippy/check/xtask (exit 5) unless `CB_OWNER_OK=1` (orchestrator only; flag file /tmp/claude-1000/nobuild-hard, backup `cb.sh.bak6`). Installing `slint-viewer` 1.18.1 (software renderer) with `cargo install` (log /tmp/claude-1000/viewer-install.log). Started session `lp-live-preview` to build tools/preview.sh + docs/native-ui/LIVE_PREVIEW.md. All working sessions told to commit on their own branch, not merge, and send me READY; I merge them and run ONE integration build/test.
- Risk: preview cannot run Rust callbacks or live data; Rust-side changes (B5 server delete, B3 version install wiring, R3 cutover, ram-fix) are only verified by the integration build.
