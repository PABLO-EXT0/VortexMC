# Cutover: ready except for a person at the window

`vortexmc/ui`, the wry/tao shell, the dev HTTP bridge and the JS build pipeline are **not removed**, and the default is **not
flipped** to the native UI: that step is the owner's. Re-run of the gate on 2026-11-16 (after the layout rows were implemented,
Decisions.md 25 and 26):

| Gate | Result |
|---|---|
| `cargo xtask uiledger check` | **passes**: 0 `todo`, 0 `disputed` (971 `done`, 626 `verified`, 31 `n/a`) |
| `cargo fmt`, `cargo clippy -D warnings` | clean |
| workspace tests | pass: every crate but `vx-shell` and `vx-ui` in one run; `vx-shell` native-only; `vx-ui` `--lib` (769) and each integration test (golden, u4, u5_pages, u6, u7_pages, u8, u9, u10_upgrade, live). A one-shot `--workspace` run is killed by the 11 GB build cgroup while linking the webview `vx-shell` |
| `cargo xtask uiram` (native-only release, thin LTO) | idle Home **67 MB** (budget 120), no growth over the 1 minute soak |

## Blockers

### 1. (cleared) The ledger gate

All 21 rows that were `disputed` after the layout restore are implemented (Prism toolbar, menu bar and news bar, host windows,
list widget, version table, console find, browse keys, Create Game, Crit's instance modals, Leather's dock and Horizon rows, the
command palette and the global key table hosted in the window). What each draws and what it still leaves out is in its ledger note.

### 2. (cleared) The owner approved every deviation (Decisions.md 20); the layout part of it was reversed by 25.

### 3. The Slint licence: option (a), the royalty-free licence, was chosen (Decisions.md 19); the attribution widget and README note
are in. The registration step with Slint is the owner's.

### 4. Known defects the cutover would ship

- (fixed) `housekeeping` (interrupted downloads, staging sweep) panicked with "there is no reactor running": `webview.rs` now
  enters the runtime like `native.rs`, and `tests/app_api.rs::housekeeping_runs_inside_the_runtime_without_panicking` joins the
  thread. Bridge calls in the native window now enter the runtime
  (fixed in U10: release notes and other fetches crashed the same way).
- The real window has not been driven by a person: no screen reader pass, no 30-minute page tour, no HiDPI 150% or Windows run
  (the gates in U9 are headless and in-process).
- Idle Home RSS passes (67 MB, budget 120), but the Instance page with 300 mods and the 30-minute soak were measured in-process only.

## What is ready

- The native-only build: `cargo build -p vx-shell --release --no-default-features --features native` links no webview library
  (16 shared libraries instead of 144, none of them GTK/WebKit/soup), idle Home **64 MB RSS** against **823 MB** for the webview build
  (6 processes, 513 MB PSS), and `cargo xtask package --native` (archive, Inno script without WebView2, AppImage without WebKit).
- Upgrade, both directions (`crates/vx-ui/tests/u10_upgrade.rs`): every old settings format back to version 1 opens in the native UI;
  what the native UI saves is read by the backend store and by the Python app.
- Ledger: 0 `todo` for U4-U9 phases except the five test rows above; every `done` row names a test that exists (a gate in `u9`).

## To cut over, once 1-3 are settled

1. `git rm -r vortexmc/ui crates/vx-shell/src/webview.rs crates/vx-shell/src/uiserver.rs`, drop `tao`/`wry`/`axum` and the `gui` feature,
   make `native` the only window, flip `--native` to the default, delete `tools/build_ui.mjs`, `tools/ui_*`, the JS tests and the
   `build-ui` task; update README, CHANGELOG, `packaging/README.md` and the docs in one reviewed commit.
2. `cargo xtask licenses`, `cargo xtask package --native` on Windows and Linux, `cargo xtask uiram` on both.
3. A person drives the window once: screen reader, keyboard only, DPI 150%, a 30-minute tour with `uiram --soak-minutes 30`.

## The installer step (`cargo xtask package --native`), read, not run

Never run in a release build yet (release builds wait for the 23:00-07:00 window). Read through `crates/xtask/src/package.rs`,
`packaging/windows/vortexmc.iss`, `packaging/linux/build_appimage.sh`; `cargo check -p xtask` is the only check done.

**Inputs**: python3 (`packaging/sync_whatsnew.py`, from CHANGELOG.md); a clean `Cargo.lock` (`--locked`); the release build
`cargo build --release --locked -p vx-shell --bin vortexmc --no-default-features --features native` (no node, no `build_ui.mjs`);
optional `VORTEX_CF_API_KEY` (baked in) and `VORTEX_SIGN_COMMAND`; `vortexmc/ui/assets/vortexmc.{png,ico}`, `THIRD_PARTY_LICENSES/`,
`LICENSE`; `tar`; on Windows Inno Setup 6 (`ISCC`); on Linux `appimagetool` (else the AppImage is skipped with a message).
**Outputs** under `dist/`: `VortexMC/` (exe, `assets/` with the two icons, licences; no `ui/`), `VortexMC-<ver>-linux-x64-portable.tar.gz`
or `-windows-x64-portable.zip`, `VortexMC-<ver>-setup.exe` (Windows, `/DNative`: no WebView2 bootstrapper or check) or
`VortexMC-<ver>-x86_64.AppImage`. The fonts, icons sprite and pages are compiled in, so nothing else is read at run time.

**Fixed by reading**: the Windows tray icon was looked up in `ui_dir()/assets`, which a native package does not have (it falls
back to a compile-time source path), so the tray would have had no icon; `App::build` now prefers `assets/` beside the exe.

**Untested**: the whole step end to end (no release build, no `ISCC`, no `appimagetool` run); the AppImage on a machine without
GTK/WebKit; the Windows installer, tray icon and `SetupIconFile` (it still points at `vortexmc\ui\assets`, so it breaks when
`vortexmc/ui` is deleted at cutover: copy the icons to `packaging/` first); signing; a Windows native build at all (the Windows
tray change is `cfg(windows)` and was not compiled here).
