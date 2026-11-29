# Next steps (written 2026-11-29)

Read this first. History: `Decisions.md`, `decisions_redesign.md`. Cutover state: `../rust-rewrite/CUTOVER.md`.

## Where things are
- Everything (redesign, rest of the Rust rewrite, final fixes, the fixes from your first test) is on branch
  **`claude/owner-fixes-e6ca9b`**, worktree `.claude/worktrees/owner-fixes-e6ca9b`. It contains
  `claude/night-rebuild-7dc64b` and `claude/night-rewrite-ef0f98`. **`main` is untouched.**
- Version in the branch is **1.2.0**. The published release is 1.1.1 (Python).
- Gates passed on Linux (numbers in `../rust-rewrite/CUTOVER.md` section 8). Windows and CI have never run.
  After the owner fixes: fmt and clippy clean, ledger checks pass; the workspace run had 1828 passed, 3 ignored and 1
  failure from a change that was then reverted, and all 842 `vx-ui` tests passed after the last change.
- Python backups: tag `python-1.1.0`, branch `python-legacy`, `/home/pablo/VortexMC-python-1.1.0-backup.tar.gz`.
- Kept old worktrees with uncommitted changes: `sidebar-scaling-issue-df3438`, `sonnet-phase-review-gate-1dc177`.
  Do not remove.

## Test the build
The binary (fast profile, built 2026-11-29 from this branch's code, includes every fix):

```
/mnt/storage/VortexMC/GITCLONE/VortexMC/.claude/worktrees/vortexmc-native-ui-port-af066c/target/fastrel/vortexmc
```

On a copy of your settings, without touching your data (copies config, the account list and instance files):

```bash
tools/real_window.sh vortex 1280x800 /mnt/storage/VortexMC/GITCLONE/VortexMC/.claude/worktrees/vortexmc-native-ui-port-af066c/target/fastrel/vortexmc
```

That copy still uses your system keychain, so a Microsoft account in it can refresh its sign-in. Add
`VORTEXMC_TOKEN_STORE=memory` in front to keep the keychain out. Running the binary without `--home` uses your real data
folder (upgrade and downgrade passed only on a synthetic folder, so back it up first).

What was and was not checked in a real window is in `../rust-rewrite/CUTOVER.md` section 9, and for the owner fixes in
`shots/owner-fixes/README.md` (the dialogs, the Add mods menu and the Content tab were not clicked there). In short,
still unchecked:
launching the game, sign-ins, installs from Discover, real Horizon builds, file pickers and drag and drop, tray,
updater, screen reader, a long soak and all of Windows.

To rebuild (about 21 minutes):

```bash
cd /mnt/storage/VortexMC/GITCLONE/VortexMC/.claude/worktrees/owner-fixes-e6ca9b && CARGO_INCREMENTAL=0 CARGO_TARGET_DIR=/mnt/storage/VortexMC/GITCLONE/VortexMC/.claude/worktrees/vortexmc-native-ui-port-af066c/target systemd-run --user --scope --quiet -p MemoryHigh=14G -p MemoryMax=17G -p MemorySwapMax=8G -- cargo build --profile fastrel -p vx-shell --no-default-features --features native --locked -j 2
```

## Put it on `main`
Do this only when you are ready for a release: **a version bump that reaches `main` builds and publishes to users**, and
this branch already carries the bump to 1.2.0.

`main` and `origin/main` are both ancestors of this branch (checked 2026-11-29), so it fast-forwards with no merge. The
1.1.1 release and its tag `python-1.1.1` are already in.

1. To run CI (Linux and Windows) without releasing: push the branch and open a pull request; `build.yml` runs on pull
   requests and only releases on a push to `main`.

   ```bash
   git push -u origin claude/owner-fixes-e6ca9b
   ```

2. When CI and your Windows test are fine: set the 1.2.0 date in `CHANGELOG.md` and commit it on the branch.
3. In the main checkout (`/mnt/storage/VortexMC/GITCLONE/VortexMC`), on `main`:

   ```bash
   git pull --ff-only
   ```

   ```bash
   git merge --ff-only claude/owner-fixes-e6ca9b
   ```

4. `git push`. This publishes 1.2.0. Secrets, the `release` environment and the CurseForge proxy are already set up.
   If `git pull` brought new commits and the fast-forward is refused, merge `main` into the branch and rerun the gates.

## Left for you
- Windows 11: fresh install, upgrade over 1.1.1 (installer and updater), UI at 100/125/150% scale, tray, taskbar. **This
  is the biggest risk: the Windows build has never run.**
- Slint registration (its licence terms are yours to accept).
- Website commit `4012bf3` (needs a force push).
- Upgrade test on a copy of your real data folder.
- Cutover: mark ledger rows `verified` after CI; move assets out of `vortexmc/ui` and replace the Python test oracle
  before the Python tree can go.

## Smaller follow-ups
- Horizon's registry and releases answer 404 (2026-11-29), so Horizon downloads, builds and the mod list fail; mod files
  can still be added by hand. Check for an official new address before changing any URL.
- Linux file pickers use zenity only; a comment in `crates/vx-shell/src/dialogs.rs` also names kdialog.
- Turning Lite or reduced motion on or off reaches the skin figure when its page is next opened.
- Security & privacy: check the Diagnostics hint in a narrow window (it fits at 1280 wide).
- The build target folder is about 215 GB (99 GB free on the disk); prune stale caches in it when convenient.
- The hover prefetch fix is new: watch that hovering in Discover feels right and that Lite mode keeps it off.
- Rate limiting in `proxy/` is Cloudflare's approximate limiter; a Durable Object would be strict.
- Preview scenes missing for Horizon runtime and instance tabs and the Skins modals.
- UI polish for 1.3.0: `UI-POLISH-PLAN.md`.

## Working rules
- Never push for the owner. No force or `-D` deletes. No Claude co-author trailers or "Generated with" lines.
- Tests and checks never touch the real data folder.
- One cargo at a time, in a memory scope:
  `systemd-run --user --scope --quiet -p MemoryHigh=14G -p MemoryMax=17G -p MemorySwapMax=8G -- cargo ... -j 2 --config profile.dev.package.vx-ui.debug=0`
  (while the VM runs: `MemoryHigh=5500M MemoryMax=7500M MemorySwapMax=11G -j 1`).
- A full test run takes about 45 minutes; `crates/vx-ui/tests/layout.rs` alone takes 20.
- Log decisions in `decisions_redesign.md`.
