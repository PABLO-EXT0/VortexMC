# Next steps (written 2026-11-27)

State of the Rust rewrite and what is left. Read this first; history is in `Decisions.md`.

## Where things are
- Final tree: branch `claude/vortexmc-native-ui-port-af066c`, worktree `.claude/worktrees/vortexmc-native-ui-port-af066c`. Not pushed, not on `main`.
- Estimates: Rust rewrite ~98%, native UI port ~97%, layouts ~97%.
- `main` moved after the branch was made: `Release 1.1.1` (published 2026-11-22, Python app; Windows scaling fix in
  `vortexmc/ui/js/components/glide.js`). `origin/main` is also one commit ahead of local `main` (629e179, LICENSE).
- Builds: `target/` holds `release/vortexmc` (built before the last UI fixes: stale) and `fastrel/vortexmc` (up to 394bf9b).
- Python backups: tag `python-1.1.0`, branch `python-legacy`, `/home/pablo/VortexMC-python-1.1.0-backup.tar.gz`.
  1.1.1 has no separate backup yet (it is in `main`'s history).
- Kept old worktrees with uncommitted changes: `sidebar-scaling-issue-df3438`, `sonnet-phase-review-gate-1dc177`. Do not remove.

## Stage A: ship 1.2.0
1. `git pull --ff-only` on `main` (in the main checkout; ask the owner first).
2. Tag the Python state: `git tag python-1.1.1 18f86b4`.
3. Merge `main` into the final branch. Expected conflicts (dry run 2026-11-27): `CHANGELOG.md` (keep both, 1.2.0 above
   1.1.1) and `vortexmc/__init__.py` (keep 1.2.0). The LICENSE commit comes along. `main` also tracks old copies under
   `docs/rust-rewrite/Native UI/` and `docs/native-ui/build.yml.new-for-owner`; they are harmless.
4. In the 1.2.0 changelog section set the release date and mention the scaling fix.
5. One at a time, nothing else compiling, gentle limits (below). None of these has ever run on the merged code:
   - `cargo fmt --all -- --check`
   - `cargo clippy --workspace --all-targets --locked -- -D warnings`
   - `VX_REQUIRE_ORACLE=1 cargo test --workspace --locked` (use `-j 2`; vx-ui tests have been OOM-killed)
   - `cargo xtask ledger check --upto 8` and `python tools/rust_ledger/check_cases.py`
   - `cargo xtask uiledger check`
   These are what `.github/workflows/build.yml` runs; a failure there blocks the release.
6. Build, owner tests the real window (checklist below).
7. Fast-forward `main` to the branch. The owner pushes (`git push`); never push for them. A version bump on `main`
   builds Windows + Linux, signs `update.json`, publishes to `PABLO-EXT0/VortexMC-releases`, tags the repo.
   Secrets, the `release` environment and the proxy are already set up (owner, 2026-11-22).
8. Windows 11 laptop: fresh install, upgrade over 1.1.1 (updater and installer), UI at 100/125/150% scale.
   The Windows build, installer and upgrade have never run: this is the biggest risk.

## Owner test checklist (not yet confirmed in the real app)
- Horizon "Build these mods?": tick and buttons visible, list scrolls to the end, tick wakes the build button.
- VortexMC layout hero fills the space between title and Launch; XMCL hero is full size.
- Horizon "pictures messed up after Cancel": never diagnosed. Possibly the clipped second line in mod rows
  (row height in `crates/vx-ui/src` snap.rs `height_at`). Ask the owner which.
- Earlier fixes: Vanilla/Fabric instance creation, Prism with saved list view, rail arrow, Horizon pictures and
  "+ Add mods", Leather Servers, changelog, Crit addons pill, Import from every page, CurseForge through the Worker.
- Idle CPU (~0%), scrolling, idle RAM (62-75 MB measured on a native-only release build).

## Stage B: UI polish, 1.3.0
See `UI-POLISH-PLAN.md`. Start only after 1.2.0 ships.

## Smaller follow-ups
- `vortexmc/ui` still exists: vx-ui `include_str!`s its css/icons/fonts/i18n and tests read the Python tree. Move the
  assets into vx-ui before deleting it.
- Rate limiting in `proxy/` is Cloudflare's approximate limiter; a Durable Object would be strict.
- WebApi's 401/403 message says "Check the API key", misleading now that CurseForge goes through the proxy.
- Preview scenes missing for Horizon runtime/instance tabs and Skins modals.

## Working rules
- Never push. No force or `-D` deletes. No Claude co-author trailers or "Generated with" lines (`.claude/CLAUDE.md`).
- The owner's data folder must not be touched by tests: use a temp copy (`tools/real_window.sh <layout> <WxH> [binary]`).
- Builds are expensive (fastrel ~33 min, release ~50 min). Batch fixes; check UI with
  `tools/preview.sh --shot <layout> <page> <WxH> dark out.png` first. Preview does not run Rust.
- Gentle build while the owner's VM runs:
  `nice -n 10 systemd-run --user --scope --quiet -p MemoryHigh=7G cargo build --profile fastrel -j 3 -p vx-shell --no-default-features --features native`
- Start the app without `flock`: `WAYLAND_DISPLAY=wayland-1 ./target/fastrel/vortexmc`
- Every status update includes the % estimates above.
- Log decisions in `Decisions.md`.
