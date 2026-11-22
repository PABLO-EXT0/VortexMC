# U3 notes: theming and layouts

Crate `crates/vx-ui`. Everything except `shell`/`shell_layout` is plain Rust, tested headless; `shell_layout` also renders the
chrome without a display (software renderer), which is how the golden and RSS tests run.

## What is in

| Module | Ports | Tested against |
|---|---|---|
| `colorcore` | color_core.js: neutrals, tint, warmth, border strength, accent fill, backdrop tones, glass look, `cssVars` | the JS itself (`tests/fixtures/color_vectors.json` made by running it): 16 looks, palette, vars, glass numbers |
| `audit` | theme_audit.js (contrast guard, swatch) | the JS failures for the same 16 looks |
| `presets` | presets.js, preset_engine.js, the file formats of services/appearance.py, appearance_schema rules | files **exported by the Python app** (`tests/fixtures/dusk.vortexpreset.json`, `night.vortextheme.json`): import, re-export is the same document; hostile files get the same words |
| `appearance` | theme.js `preview`/`commit`/`adopt` (200 ms merged save, stale replies) | unit tests |
| `autotint` | auto_tint.js, hero/accent.js, scene.js accent | the JS (`tint_vectors.json`) |
| `glass` | ADR 1: backdrop (picture or backdrop.css gradient, scrim) and the blurred copy, half resolution; glass_sheen.js | blur/saturate/gradient unit tests; golden |
| `motion` | motion/*.js maths, spring, tokens (reduced 0, Lite 0.5, OS wish), keyframes parsed from the CSS (52), alive flags, loading gate, sound prefs | the CSS (the printed spring curve equals `spring_curve()`), the ledger's keyframe list |
| `layouts` | layouts.js, registry.js (data), `validate`, `pick`, the chrome of each layout | the JS registry (regenerated and compared), `config.py` LAYOUTS |
| `theme_editor` | theme_editor.js and fields without widgets, Theme Lab token table | unit tests |
| `tokens` | the 269 tokens under every theme x layout x surface | `declared_names()` |
| `shell_layout` + `ui/layouts.slint` | the rail, top bar and status line of all five layouts, one component, geometry and colours from the `LayoutTheme` global | goldens, live switching |

`Theme::apply` now runs the colour pipeline (`apply_look`) and two evaluator gaps found by the golden test are fixed
(`calc()` inside a `color-mix` percentage, `html:is(...)` selectors). `shell.slint` is touched in three places (import,
`LayoutChrome { ... }` around the content area, the content area is transparent under glass); `shell.rs` in four (`paint`
calls `paint_chrome`, `navigated` sets the route, the nav click handler, `pub mod ui`).

## Golden gate

`cargo test -p vx-ui --test golden` renders every layout x theme that has a screenshot (vortex: dark, light, glass-dark, glass-light,
amoled, high-contrast; the other four: dark, light, glass-dark = 21 shells at 1100x800) and compares the chrome regions with
`docs/native-ui/golden/*-home.png` (method and tolerance: Decisions.md 3). Result: **all 36 regions within tolerance, 0 misses**.
Largest differences (max channel, of 255): Crit/Leather top bar 9-10 (the webview draws that bar a shade darker than `--surface-1`:
it is a translucent bar over the page picture), Vortex glass-dark bar 12, Vortex glass-light bar 7 and rail 2, everything else 0-3.
Renders are written to `target/native-ui-golden/` with `report.json`; `live-first.png` / `live-again.png` come from the live test.
Disputed (ledger): `theme/glass-dark`, `theme/glass-light` (ADR D1, the blur is of the wallpaper, not of what moves under a panel).

Not compared, on purpose: page content, text and icons (pixel diffs of text measure hinting, and page bodies arrive in U4+), the
title bar (U1), the golden's `instance`, `new-instance`, `palette` and `shortcuts` screens (overlays of later phases).

## Live switching

`tests/live.rs` switches layout, theme, glass and the rail on one window: no stale state (going back draws the first frame again,
only title glyph anti-aliasing may move), Lite and reduced transparency turn glass and sheen off at once, reduced motion zeroes the
durations. A layout switch is instant; only the compact rail slides (`--dur-4`, ease-out). The 220 ms look crossfade is a colour
animation on the chrome (Decisions.md 6).

## RSS with glass on and off

Window 1100x800, headless software renderer inside the test process (debug build; numbers are deltas, not the app's RSS):

| | RSS |
|---|---|
| glass off (Vortex dark, shell drawn) | 50.4 MB |
| glass on (glass-dark: backdrop + blurred copy as Slint images) | 54.6 MB (+4.2 MB) |
| back to a solid theme (both buffers freed) | 47.0 MB |

The two pixel buffers are 0.88 MB each (1.76 MB; 2.5 MB at 1400x900); the rest is Slint's own image copy. Glass off allocates nothing
(`paint_chrome` drops both images). 

Whole process, release build (`vortexmc --native`, Linux/Wayland, empty Home, 14 s after start, default window, built before the
wallpaper loader was added, so no picture): **115.5 MB with `theme: dark`, 122.5 MB with `theme: glass-dark` (+7 MB: both buffers, Slint's
copies of them, the gradient pass).** Solid looks are inside the 120 MB Home budget; glass is 2.5 MB over it, and the backend is 95 MB
of the total (U1 notes). A chosen wallpaper adds its decoded size (kept at most 1600 px on the long side, at most 10 MB).

## What the next phases must do

- **Animate your own colours**: a look change crossfades (`--dur-3`, zero under reduced motion); Slint globals cannot animate, so each
  component animates its `background`/text colour (see `Panel` and `NavItem` in `ui/layouts.slint`).
- **Glass panels**: reuse `Panel` (it draws its slice of the blurred backdrop, the tint and the sheen). Cards in lists are plain
  translucent fills (glass.css "repeated items"), not `Panel`.
- Pages that change the look per instance call `presets::sync_binding` with the route hash and `Layers::effective` to get the ui to
  apply, then `Theme::apply`; `autotint::refresh_auto_tint` supplies the `auto-tint` layer after the host decoded the picture/skin.
- Wallpaper: the host decodes `bg_image` (any size) to RGBA, calls `shell_layout::set_wallpaper(Some(Pixels))`, then repaints; it is
  halved until it is at most 3x the texture size, never kept at full size.
- Page-body rows of the layouts are not done here (Decisions.md 8). By module: Prism `addinstance browse gpages index instance isettings
  kit logpage main misc resources saves settings state` (+ its dialogs and bridge calls), Crit `accounts addons addons_modal create
  current header home import instances kit modalroutes modals servers settings_groups skins status`, XMCL `create home instance tasks`,
  Leather `bar home horizon`.

## Still `todo` in U3, and why

| Rows | State |
|---|---|
| `component/components/rail.js sidebar.js topbar.js presetchip.js` | chrome drawn and golden-tested; glide pill, tooltips, collapse button, crumb, tools and the chip menu need the kit (U2) |
| `component/components/theme_editor.js theme_editor_fields.js`, `page/themelab`, `route/themelab` | model done (`theme_editor.rs`); panel and page bodies use kit controls (U7) |
| `component/components/titlebar.js` | built in U1 (`shell.slint`); not re-tested here |
| `component/components/skyline.js` | not ported (instance art, decorative; needs the block-art helpers of U4) |
| `motion/js/pointer`, `motion/js/page` | tilt/magnetic effects; page ghost (needs the outlet of U4) |
| `motion/js/animate` | disputed: Web Animations driver, replaced by Slint `animate` + `Keyframes::at` |
| `layout/*` page modules, `bridge_call/layouts/*`, `dialog/*/prismlayout.*`, `shortcut/key/*` of layouts | Decisions.md 8 |
| `sound/*` | U2 |
| `event_use/*@rail`, `*@index` | task/game badges on the rail: with the pages that raise them |

## Things to know

- Headless rendering needs its own process: Slint wants one thread and one platform for the life of the process, so `tests/golden.rs`
  and `tests/live.rs` are separate integration tests with one `#[test]` each that does everything on one thread.
- The `ui_scale` / DPI path is unchanged from U1; the textures are made for logical window size and remade when it changes.
- High contrast is always solid (`surface_of`): glass-only tokens (`--g-*`) do not exist there, by design.
- Keyframes whose `from` is missing (`tip-in`, `page-dim`) start at the resting pose, as CSS does.
