# VortexMC project rules

Read this before any work on VortexMC, whoever (or whichever account) picks the work up.
These are the owner's standing rules, collected from earlier sessions (Dec 2026).

## How work is done

- **Plan first, then wait.** For bigger changes, write a plan and do not start code until the owner approves it.
- **Step by step.** After each approved stage: commit, push to GitHub, report back, and wait for the owner's check-in before the next stage.
- **Who does what.** A strong model (Opus) plans and reviews. Hands-on work (reading code, edits, commands, commits) goes to fresh Haiku workers, one task each, in their own git worktree. Use Sonnet only after Haiku fails the same task twice. The owner likes parallel swarms ("swarm it and finish fast") as long as workers own separate files.
- **Commits** go through `scripts/vcommit.sh "<message>" [paths...]`. Do not add `Co-Authored-By` or "Generated with" lines.
- **Branches.** Work on a `claude/...` branch, open a PR to `main`. A single integrator merges finished work into `main`. Ask the owner before any public release or tag. Never bump the version directly on `main`.
- **Progress.** The owner wants regular progress updates.

## Build, test and CI

- Build and test only in a cloud container plus the cached GitHub CI. Never use the owner's own computer for builds.
- Before a push: `scripts/ci-gate.sh` (about 10 minutes) and a Windows `cargo check`. One push per Build round.
- Reuse cached CI (the Build workflow caches; dispatch with `gh api repos/PABLO-EXT0/VortexMC/actions/workflows/build.yml/dispatches`) and a warm target dir instead of building from scratch. Skip the local `package --native` step; let cached CI build it.
- Cloud setup for `ci-gate.sh`: Rust toolchain 1.100.0 with rustfmt, clippy and the `x86_64-pc-windows-gnu` target; apt packages `libdbus-1-dev libfontconfig1-dev libxkbcommon-dev libwayland-dev gcc-mingw-w64-x86-64 libxkbcommon-x11-0`.
- Many parallel worktrees sharing one `CARGO_TARGET_DIR` fill the disk fast. Use `CARGO_INCREMENTAL=0` and prune old per-worktree hash dirs under `target/debug/build/<crate>/`.
- AppImage: a push to `main` skips packaging when the `Cargo.toml` version is already released. To get one, dispatch `build.yml` on `main` with `inputs[appimage_only]=true`; the artifact is `VortexMC-linux`.
- Windows screenshots: dispatch `build.yml` on a `claude/` branch with `inputs[screenshots]=true`; artifacts `ui-shots-windows` / `ui-shots-linux`.

## Screenshots and review

- Render locally with `scripts/local-shots.sh <dir> all|live|Route@state,...`.
- The owner wants every reachable page judged, all marked good, and delivered as a gallery (Linux and Windows columns).
- Each fix must be shown with a screenshot; animations with frame strips (see `docs/motion-glass/PLAN.md`).

## Code limits

- `xtask lint-size`: `vx-ui-pages` max 4000 lines, 800 lines per file. Page modules were split into `vx-ui-accounts`, `vx-ui-horizon`, `vx-ui-panels`, `vx-ui-instance_more`, `vx-ui-settings_more` (`page.rs`). Add new page code there.
- New native-only bridge methods must be listed in `NATIVE_ONLY` (`crates/vx-content/src/content/bridge.rs`) or the ledger check fails.
- UI symbols must come from bundled Nunito (`crates/vx-ui-slint/assets/fonts/Nunito.ttf`) or `ui/icons` SVGs. Windows and minimal Linux lack fallback glyphs (for example ⬡, ⓘ, ⌄ can draw blank).

## Design decisions already made (do not change)

- Accent colour `#FFBC79` and the Home hero status text are the owner's calls.
- The top-left logo is the small vortex icon, tinted from the current wallpaper palette.
- Sakura glass (PR 12) is discontinued: never touch it.

## Glass and motion system

- Shared glass: `ui/widgets/frost.slint` exports the `Backdrop` global (blurred wallpaper + window size, bound in `app.slint`) and `FrostPanel` (`tint`, `tint-alpha`, `edge`). Tokens in `ui/tokens.slint`: `glass-strength` (Settings glass slider), `frost-tint`, `frost-alpha`, `frost-alpha-strong`, `frost-edge`, `frost-highlight`.
- Motion: use only `ControlStyle` durations and easings (`ui/controls/style.slint`) so reduced-motion turns everything off. Entrance pattern: an init-set `shown` bool, stagger `delay: min(i, 8) * 40ms`.
- Pitfall: giving a `Text` a `y` drops its implicit full-height fill; set width and height to the parent.
- Pitfall: a scrim inside a page only covers the page box, not the window.
- Home covers: custom per-instance picture (`vortex-cover.png`), else a screenshot at least 480 px wide, never a world icon; no cover gets a palette gradient.
- Bundled wallpapers are `include_bytes!` in `crates/vx-home/src/appearance.rs`.

## Current work

See `docs/motion-glass/PLAN.md` for the launcher-wide motion, glass and bug-fix plan, and `docs/motion-glass/PROGRESS.md` for which stages are done.
