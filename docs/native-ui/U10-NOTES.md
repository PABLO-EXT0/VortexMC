# U10 notes: packaging, parity audit, upgrade, cutover verdict

**Verdict: NOT READY** (`CUTOVER.md`): nothing was deleted and the default was not flipped. The measurements below are real; what
blocks the cutover is the ledger (231 `todo`), 29 disputed rows and the open Slint licence.

## 1. Packaging without webview libraries

- `crates/vx-shell`: the tao/wry window moved to `src/webview.rs` behind the `gui` feature and the binary no longer *requires* it:
  `cargo build -p vx-shell --release --no-default-features --features native` is the native-only program. Default features are
  unchanged (webview build as before).
- `cargo xtask package --native [--app-only]`: builds that, skips the JS bundle, ships `assets/` icons instead of `ui/`, passes
  `/DNative` to Inno Setup (`packaging/windows/vortexmc.iss`: no WebView2 bootstrapper, no WebView2 check, icons from `assets\`), and
  the AppImage script picks the icon from `assets/` (no WebKit needed). Not run end to end here: it needs the Inno Setup compiler
  (Windows) and `appimagetool` (not installed); the build it wraps was run, and so was the staging code path's compile.
- Licences: fonts (OFL texts) were already in `THIRD_PARTY_LICENSES/`. The Rust crates of the native UI (Slint and its dependencies) are
  **not** in `THIRD_PARTY_LICENSES/rust` yet: `cargo xtask licenses` regenerates it from `cargo tree -p vx-shell` (now with Slint), but
  what to record depends on the licence the owner picks (CUTOVER.md 3).

### Size and memory (Linux x86-64, release, fat LTO; idle Home, dark theme, 18-45 s after start)

| | webview build (default features) | native-only build |
|---|---|---|
| executable | 58.6 MB | 57.8 MB |
| shared libraries linked | 144, including libwebkit2gtk-4.1, libjavascriptcoregtk, libsoup | 16, none of GTK/WebKit/soup |
| processes | 6 (WebKitWebProcess, WebKitNetworkProcess, ...) | 1 |
| RSS, whole tree | **823 MB** (main process 336 MB) | **64 MB** (65.7 MB after the 30 s warm-up, then 49.8 MB after 6 minutes: no growth) |
| PSS, whole tree | 513 MB | 51 MB |

The same binary with default features and `--native` (webview libraries linked, GTK loaded by winit) measures 132 MB RSS: the saving
needs the native-only build. The webview build also needs WebKitGTK installed on the user's machine (or WebView2 on Windows); the
native one needs nothing. The installer is smaller by the WebView2 bootstrapper (about 2 MB) and the whole `ui/` folder.

`cargo xtask uiram --bin PATH` passes (idle Home 64 MB against the 120 MB budget; no growth after warm-up). Its first run failed
the "grows under 10 MB" check because the baseline was taken at 15 s, before Home had loaded what it reads; the baseline is now taken
after 45 s.

## 2. Parity audit

- `python tools/rust_ledger/audit_sample.py`: a seeded (1110) 15% sample of the `done` rows of every kind, **108 rows**
  (`docs/native-ui/parity-sample.json`). Automatic checks on all of them: the `rust_path` exists (every path of a multi-path row), a
  bridge-call row's method name is a string literal in the Rust code, the JS source it ports exists, and (all rows, not only the
  sample, in `u9`) the test it names exists. **0 failures.** The audit found its own script's bug (multi-path rows) and nothing in the rows.
- **Checked by hand against the JS (6 rows, all match):** `bridge_call/components/task_row:pause_download` (name, one argument),
  `bridge_call/components/datafolder:restart_app` (name; the native window also quits when it succeeds), `sound/toggle-on` (both notes,
  frequencies, lengths, gains), `setting_control/background/blur` (slider 0-30, `bg_blur`), `dialog/risk/L15` (title keys, footer,
  button words, red/amber banners and the argument list), `dialog/horizon_trust/...` (U8: every block in the JS order).
  The other 102 sampled rows have only the automatic checks. **A full by-hand pass of 108 rows was not done.**
- `todo` rows: 231 (CUTOVER.md 1). `disputed` rows: 29, listed with their reasons in `DISPUTED.md` for the owner; none was decided here.
- A bug found by the audit work in U9, fixed: Crit's and Leather's rail items for Addons, Skins and Servers did nothing when clicked.
- Two bugs found by running the release binary, fixed: bridge calls and the housekeeping thread ran outside the tokio runtime
  (release notes crashed; Decisions.md 16).

## 3. Upgrade test from a webview-era data folder, both directions

`crates/vx-ui/tests/u10_upgrade.rs` (3 tests, pass):

- **Old to native:** the seven formats of `tests/test_old_settings_render.py` (version 1 colours, a removed theme and layout, empty,
  version 3 glass, version 6 saved theme, version 7 page accents, junk) load through the backend's `ConfigStore` and paint in the native
  UI: a shipped theme, every token the chrome reads resolves, a layout that exists, saved presets and themes are readable records, the
  contrast guard runs, the start route exists; junk is dropped, not rendered.
- **Native to webview:** a look committed the way the native UI does it (`Appearance::commit`, one `set_config`-shaped patch) is accepted by
  the same store and read back fresh from disk; a preset file and a theme file made by the native UI are accepted by the Python app
  (`appearance.parse_preset` / `parse_theme`, run when Python is available).
- Not done: a real data folder of a user (instances, worlds, accounts) opened by hand in both builds, and the window position/size
  restore across the two shells (the native window restores its own saved placement: U1).

## 4. Cutover

Not done: see `CUTOVER.md`.
