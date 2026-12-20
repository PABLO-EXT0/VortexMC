# Dev notes carried over from the previous account's project memory

## Local pre-flight (CI Build takes 20-30 min, never push code expected to fail)
- scripts/ci-gate.sh runs the CI checks in order (toolchain 1.100.0): fmt, clippy --workspace --all-targets -D warnings, tests (vx-shell with --no-default-features), `cargo xtask ledger check --upto 8`, lint-size, package.
- Windows: `cargo +1.100.0 check --target x86_64-pc-windows-gnu -p vx-shell` (needs mingw-w64 + rustup target).
- New bridge methods need a row in docs/rust-rewrite/ledger/api.json or the ledger check fails.
- Size caps: 4000 lines per crate, 800 per .rs, 500 per .slint (xtask lint-size). Run lint-size with an unshared target dir.
- Fresh container needs: libdbus-1-dev, mingw-w64, libxkbcommon-x11-0, xvfb, xdotool, lld. slint-compiler 1.19.1 for a quick Slint check (`slint-compiler ui/app.slint` in crates/vx-ui-slint).
- Local AppImage: appimagetool from GitHub releases, then `APPIMAGE_EXTRACT_AND_RUN=1 RUSTFLAGS="-C link-arg=-fuse-ld=lld" cargo +1.100.0 xtask package --native` -> dist/.
- Screenshots: `SHOTS_TIMEOUT=600 scripts/local-shots.sh <out> live` (fixture home, offline). The app does not exit after the tour: pkill target/release/vortexmc once the PNGs exist.
- Container memory: vx-ui-slint tests and default-feature vx-shell tests OOM; CARGO_BUILD_JOBS=1-2 helps. Prune target/*/build to the newest 2 hash dirs if disk fills; never create a swapfile.
- Commits via scripts/vcommit.sh (authorship rotation). Set git user.name PABLO-EXT0 / email 287745127+PABLO-EXT0@users.noreply.github.com first.

## CI
- Build workflow runs on PRs, pushes to main and manual dispatch only; pushing a claude/ branch runs nothing. Opening a PR adds a second Build.
- Artifact downloads are blocked from the cloud sandbox (blob storage host); build AppImages locally.
- vx-ui (generated Slint) dominates compile time. Repo cache budget is 10 GB.

## Slint gotchas
- `a.mix(b, f)` keeps f of `a`.
- DialogFrame children are laid out inside the card (use `dialog.card-width`); TransferFrame is the opposite.
- Software renderer ignores scale/rotation: animate opacity and x/y.
- Every colour literal #RRGGBBAA. Pages stay alive with `visible`, not `if`. Motion durations from ControlStyle.
- Header logo is the vortex swirl (chrome/vortex-swirl.png), never the gold V tile.
