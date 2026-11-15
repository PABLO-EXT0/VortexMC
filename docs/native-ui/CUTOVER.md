# Cutover: NOT READY

`vortexmc/ui`, the wry/tao shell, the dev HTTP bridge and the JS build pipeline are **not removed**, and the default is **not
flipped** to the native UI. The ledger gate (`cargo xtask uiledger check`) does not pass, and a legal decision is open. Everything
else that U10 asks for is done and measured (see U10-NOTES.md); this file lists what stands in the way and what each needs.

## Blockers

### 1. The ledger has 231 `todo` rows (the gate is "zero")

| Rows | What they are | What finishes them |
|---|---|---|
| `layout/*` 53, `bridge_call/layouts/*` 107, `dialog/*` of the layouts 19, `shortcut/*` 34, `event_use/*@rail`/`@index` 4, `component` 7 | the **page bodies of the four non-default layouts**: Prism's Browse/Instance/Saves/Resources/... windows, Crit's Accounts/Addons/Instances/Skins/... pages, XMCL's Create/Instance/Tasks, Leather's Home/Horizon, and the rail/header parts that need kit widgets | One Slint arrangement per layout for pages that exist for VortexMC's own layout (Decisions.md 8). The data and flows exist (U4-U8); this is layout work: about 4,000 lines of JS in `js/layouts/{prism,crit,leather,xmcl}layout/` and `css/layouts/` |
| `motion/js/pointer`, `motion/js/page` | tilt/magnetic pointer effects; the page-leave ghost | per-widget transforms in the kit; the page outlet |
| `test/test_*` 5 | the layout page tests above and `test_alive_browser` (pointer effects) | the rows above |

### 2. 29 `disputed` rows need the owner's decision (listed, not decided): `DISPUTED.md`

Glass blur is of the wallpaper only (ADR D1), the Web Animations driver has no native form, the Horizon gate opens the Accounts page
instead of the sign-in dialog, no clipboard call for "Copy command", no OS file drop onto Horizon mods, drag-to-reorder of presets
and tabs, hover preview of a look, the outside-cursor tracking of the hero, and the rest in the file.

### 3. The Slint licence (ADR 0001, open since U0)

Slint is `GPL-3.0-only OR Royalty-free-2.0 OR Software-3.0 (commercial)`. VortexMC is MIT. Shipping a native binary needs one of:
(a) the Slint **royalty-free** licence (free, requires attribution: the AboutSlint badge or a note in the app and on the website, and a
registration step with Slint), (b) a commercial licence, or (c) relicensing the whole program GPL-3.0. A session cannot choose this.
`THIRD_PARTY_LICENSES/rust` must also be regenerated (`cargo xtask licenses`) so it lists Slint's crates and their licence texts;
that was not done because the licence it would record is the one the owner has not picked.

### 4. Known defects the cutover would ship

- `housekeeping` (interrupted downloads, staging sweep) panics at start with "there is no reactor running" in both shells
  (the thread is spawned outside the runtime; backend crate, not touched). Bridge calls in the native window now enter the runtime
  (fixed in U10: release notes and other fetches crashed the same way).
- The real window has not been driven by a person: no screen reader pass, no 30-minute page tour, no HiDPI 150% or Windows run
  (the gates in U9 are headless and in-process).
- Idle Home RSS passes (64 MB, budget 120), but the Instance page with 300 mods and the 30-minute soak were measured in-process only.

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
