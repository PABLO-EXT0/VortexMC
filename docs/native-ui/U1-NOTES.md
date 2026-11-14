# U1 notes: vx-ui core

Crate `crates/vx-ui` (lib, tested headless) and `vortexmc --native` (feature `native`, default on, in `crates/vx-shell/src/native.rs`).
The webview shell is still the default. `vx-ui` does not depend on `vx-shell` (the `vortexmc` binary lives there, so that would be a
cycle): the process owner hands it a `NativeHost` (bridge call closure, event bus, placement, window command channel, callbacks).

Try it: `cargo run -p vx-shell -- --native` (add `--home DIR` for a scratch data folder). Dev aids: `VORTEXMC_UI_SNAPSHOT=out.ppm`
(`VORTEXMC_UI_SNAPSHOT_MS`) writes the rendered window; `VORTEXMC_UI_FONTTEST=1` shows each family at weights 300-800.

## What is in

| Module | Ports |
|---|---|
| `bridge` | api.js: envelope, `missing`/`bad_response`, events; calls on plain std threads |
| `store`, `core` | store.js; app.js `boot()` (four parallel reads), `task`/`accounts` events, `report_ui_error`, `get_onboarding` |
| `routes`, `router`, `session` | routes.js, router.js (history, deep links, lifecycle, axis, stale tokens), session.js |
| `i18n` | i18n.js: all locale files embedded, fallback, plurals, grouping, pseudo-locale, live switch |
| `theme`, `color` | tokens.css + themes + 12 other sheets parsed as data (269 tokens = the ledger), `var()`/`calc()`/`color-mix()` (srgb, oklch) evaluator, preboot `apply()` |
| `fonts`, `icons` | fonts.css manifest + TTFs; Lucide sprite, 12 block icons, project glyphs (hash and RNG match the JS) |
| `splash`, `startup`, `prefetch`, `whatsnew` | splash/timing.js, startup.js, prefetch.js, whatsnew.js |
| `overlay` | toast, tooltip, dialog, live-region and Tab-wrap state machines (widgets are U2) |
| `single`, `host`, `shell` | single instance + link hand-over (relaunch-safe), host contract, the Slint window |

## Measured

- Release build, Linux/Wayland, empty shell on Home (splash off after 1.4 s): **RSS 115 MB** (PSS 103 MB), flat for 60 s, idle CPU about 0
  (timers are armed only for real deadlines). The backend alone (webview shell, headless dev bridge) is 95 MB, so the shell costs about
  **20 MB**. The Home budget is 120 MB for the whole process: the backend is already 80% of it. 4 tokio workers instead of 28: 114 MB
  (threads 67 to 19, RSS unchanged), so thread count is not the cost.
- Start-up log line is the webview build's (`Start-up: first_paint=82 interactive=1480 splash_ms=1400 boot_ms=84 kind="cold" splash=true`).
  `first_paint` is the first timer tick after `show`, not a compositor mark.
- Binary 33 MB (release, LTO), which includes the whole backend.

## ADR 0001 "verify in U1" items

- **Variable font weight axis: works** (Onest, Inter, Bricolage, Atkinson at 300-800) **but only if one file per family is loaded.** With the
  latin-ext subset loaded next to the latin one, weights 300 and 400 fell back to the system font. So the four latin-ext faces are
  converted, kept and not loaded: ledger rows `disputed`. Bricolage's internal family name is `Bricolage Grotesque 96pt ExtraBold`
  (`fonts::native_family`).
- **`ui_scale`**: `ScaleFactorChanged(os * ui_scale)` works; 130% looked crisp in a snapshot. Not checked on Windows or at 150% on a HiDPI panel.
- Not tried (not U1): `source-clip` glass at 4K, file drop on Wayland/Windows, woff2 ligatures of Material Icons (XMCL layout).

## Carried to later phases (rows say PARTIAL)

preboot.js wallpaper decode/bake/ghost, `color_core` tint and glass (U3); router transition, skeleton and not-found/error widgets (U2/U3);
splash intro keyframes (U3); session scroll restore needs a scrollable outlet (U4); rail, topbar, tasks pill, account menu etc. initialised by app.js.

## Things to know

- Window position is restored after `show` (monitors are only known once the window exists), so a saved position can flash at the OS default first.
- `housekeeping` panics at start ("there is no reactor running") in both shells: pre-existing backend bug (ADR 0001 section 1), not touched.
- Taskbar progress (`WindowCmd::Progress`) is ignored by the Slint window; the Windows taskbar backend in vx-shell handles its own.
- Tray: the backend's tray hooks run in `on_ready` exactly as in the webview shell; not exercised on Windows here.
- The shared tree `sonnet-phase-review-gate-1dc177` has uncommitted edits in `crates/vx-shell/src/main.rs` (the same plain-thread fix for
  `block_on` that `vx-ui`'s bridge uses), so this branch could not be merged into it without touching that work.
