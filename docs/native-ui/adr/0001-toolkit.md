# ADR 0001: native UI toolkit

Status: **proposed** (the plan's gate says "accepted": a human accepts it after reading the disputed list in section 5).
Date: 2026-11-14. Phase U0.

## Decision

**Slint 1.x with the software renderer** (`SLINT_BACKEND=winit-software`, features `renderer-software`, `backend-winit`),
no GPU stack. The 3D skin viewer is a small CPU rasteriser drawn into an image. Everything below is how each hard
problem from PLAN.md section 3 is answered; items marked **verify in U1** are claimed from the toolkit's documented
behaviour and not yet proven by the spike, and U1 must prove or revise them before U2 starts.

## 1. Measurements

Spike: `spikes/native-ui/{slint,egui,iced}`, the same three screens in each (Home with hero and three cards, Instances
list of 200 rows, Mods list of 300 rows plus a modal dialog), driven by a 16 ms timer that cycles the screens and
scrolls continuously. Release builds, Linux (Wayland, 28 cores, Mesa), 1100x800 window. RSS is `VmRSS` of the
process read from `/proc/self/status`; CPU is user+system seconds over the run.

| Toolkit and renderer | RSS at start | RSS at end | Run | CPU s | Binary |
|---|---|---|---|---|---|
| **Slint, software (winit)** | 18.7 MB | 23.4 MB | 300 s | 21.7 | 17 MB |
| Slint, FemtoVG (OpenGL) | 173.5 MB | 187.8 MB | 40 s | 0.19 | 17 MB |
| egui 0.31, glow (OpenGL) | 164.3 MB | 170.9 MB | 40 s | 2.3 | 7.6 MB |
| iced 0.13, tiny-skia (software) | 48.9 MB | 53.5 MB | 40 s | 16.4 | 7.4 MB |
| Slint, FemtoVG (OpenGL), second run | 108.8 MB | 126.2 MB | 120 s | 4.2 | 17 MB |
| egui 0.31, glow, second run | 101.0 MB | 108.8 MB | 120 s | 5.1 | 7.6 MB |
| iced 0.13, tiny-skia, second run | 48.8 MB | 57.1 MB | 120 s | 43.7 | 7.4 MB |
| **Webview baseline** (vortexmc 1.1.0 debug build, empty profile, Home, real backend) | | **766 MB** summed over the process tree (PSS 466 MB) | idle | | |

Baseline detail: main process 278 MB (this is the Rust backend and shell in a *debug* build), `WebKitWebProcess`
359 MB, `WebKitNetworkProcess` 108 MB, `glycin-svg` 17 MB. A release baseline and the backend's own release RSS must be
recorded in U1; the budget in PLAN.md rule 6 (Home at most 120 MB) is for the whole process **including the in-process
backend**, so the UI itself has roughly 120 MB minus the backend's release RSS. The backend share is unmeasured here.

What the numbers do and do not say:

- Any OpenGL path costs 100-190 MB before a single real image is loaded (Mesa and driver mappings; the same binary
  measured 174 MB in one run and 109 MB in another, so GL numbers here are noisy). That alone puts at risk FemtoVG, Skia-on-GL, egui-glow and iced-wgpu for a 120 MB budget, and Slint-software is the only candidate with a wide margin. Software rendering costs CPU instead:
  Slint-software spent 21.7 s of CPU in 300 s while animating a full-window scroll at 60 fps (7%), and will spend about
  zero when idle because Slint only repaints damaged regions.
- iced software is 2x the RSS and 4x to 10x the CPU of Slint software here (16 s per 40 s, 44 s per 120 s, against 22 s per 300 s), because iced rebuilds the widget tree
  every frame and has no virtualised list (the 300 rows are real widgets).
- The spike has plain rectangles and text only: no photographs, no fonts beyond the default, no glass. Real RSS will
  grow with decoded images, the 12 fonts and the Theme data. The U0 numbers are the floor, not a forecast. U1 repeats
  the measurement with the real shell, fonts and wallpaper.
- Not measured: Windows and macOS (no machine here), Skia renderer (its GL/Vulkan path would sit with the other GPU
  paths; the software numbers decide the toolkit), time to first paint (the harness measures time to the first timer
  tick, and the three programs set their clock at slightly different points, so those figures are not comparable and
  are left out of the table), 5-minute soak for egui and iced (they ran 40 s and 120 s; RSS rose 7-17 MB in each run, which
  a 5-minute run would have to separate from a leak).
- The webview baseline was started with an empty profile; the backend's housekeeping thread panicked at startup with
  "there is no reactor running" (`crates/vx-shell`, debug build). It did not stop the app, and the backend is frozen,
  so this is reported here and not touched.

## 2. How each hard problem is answered

| Problem | Answer |
|---|---|
| **Glass / backdrop blur** | No per-frame blur. When the wallpaper or the glass settings change, Rust renders a blurred, saturated, tinted copy of the wallpaper once (`image` crate, separable box/Gaussian approximation, at half resolution). Each glass panel draws an `Image` of that texture clipped to the panel's rectangle in window coordinates (`source-clip-x/y/width/height`), then its tint and border on top. `glass_blur`, `glass_opacity`, `glass_sat`, `tint_*` map to the pre-pass parameters. Deviation (disputed, section 5): content that moves *under* a glass panel (a list scrolling behind a floating bar) is not blurred, because the blur is of the wallpaper only. **verify in U1**: `source-clip-*` under the software renderer at 4K. |
| **Runtime layouts** | Layouts are compiled `.slint` component trees (`vortex`, `prism`, `xmcl`, `crit`, `leather`); the root holds `if Shell.layout == "crit": CritShell {}`. Only the active one is instantiated, so the unused four cost no RSS. Pages are layout-independent components that take the layout's slots. No custom user layouts exist in the Python app, so none is needed. |
| **Themes, presets, theme editor** | Data. One `global Theme` holds all 269 tokens (colours, radii, density, durations, `ui_scale`) as properties; Rust fills it from the 6 theme records and the user's overrides, so a theme switch is a property batch, no recompile. Presets and the editor keep the Python file formats (round-trip test in U3). |
| **3D skin viewer** | CPU rasteriser in Rust: the player model is 12 boxes (body parts and overlay layers), transformed per frame, drawn into a `SharedPixelBuffer` shown by an `Image`; runs only while the viewer is open and is freed on close. No wgpu (a GPU context cost 100+ MB in the runs above). |
| **Fonts (12 woff2)** | Slint loads TTF/OTF, not woff2. Convert at build time (`xtask` step using the `woff2` crate or `fonttools`) and embed. Inter, Onest, Bricolage Grotesque and Atkinson Hyperlegible Next are variable (`wght`); **verify in U1** that Slint's software renderer honours the weight axis. If not, instance the axis into static 400/500/600/700 files (`fonttools varLib.instancer`), still under 12 files. `material-icons.woff2` is replaced by the 66 symbols of `assets/icons.svg`, rendered as SVG images (colourised from the theme). `roboto-*` stay as is. |
| **Virtual lists** | Slint `ListView` instantiates only visible rows (the spike scrolls 300 and 200 rows at 23 MB). Page state is dropped when leaving a page (U5). |
| **Markdown** | `pulldown-cmark` events mapped to a model of blocks (heading, paragraph, list, code) rendered by Slint `Text` rows; links open through the external-link confirmation. Slint rich text is limited, so inline bold/italic/links are separate `Text` runs in a flow row. Used for changelogs and release notes. **verify in U1** against the longest changelog. |
| **Colour picker** | Custom component: an HSV square plus hue strip drawn from a Rust-generated image, hex field, same `hexToHsv` maths as `components/colorpicker.js`. |
| **Drag and drop** | `winit` file-drop events through Slint's winit hook (`WinitWindowAccessor`, behind `unstable-winit-*`); dropzone, skin import and mod import use it. **verify in U1** on Wayland and Windows. In-app drag (reordering tabs, list rows) is pointer events in Slint. |
| **File dialogs** | `rfd` with the XDG portal backend on Linux (no GTK needed), native dialogs on Windows and macOS. |
| **Tray** | `ksni` (pure D-Bus StatusNotifierItem) on Linux, `tray-icon` on Windows and macOS. The webview shell's tray behaviour is the spec. |
| **DPI and `ui_scale`** | Slint follows the monitor scale factor; `ui_scale` (zoom) is applied by dispatching `ScaleFactorChanged(dpi * ui_scale)` to the window, so one multiplier covers every length. **verify in U1**: text stays crisp at 125% and 150%. |
| **IME, RTL, CJK** | Slint supports IME on winit and bidi shaping; CJK falls back to system fonts. Only `en` exists in `vortexmc/ui/js/i18n` today, so the golden set has one locale; a second locale (and an RTL pseudo-locale) must be added before U9 to test this at all. |
| **Accessibility** | Slint's AccessKit integration is on with the winit backend; every control gets a role and label from the i18n keys. U2 adds a tree test per component. High contrast is a theme; reduced motion zeroes the `Theme` durations. |
| **Motion and sound** | Slint `animate` for fixed easings (cubic-bezier from `motion.css`); the spring easing and `glide`/`flip` are Rust-driven timers writing properties. Sounds: `rodio` or `cpal` synthesising the 7 cues from `sound.js`'s note table, no audio files. |

## 3. Alternatives rejected

- **egui**: 101 to 171 MB with glow, and it repaints every frame while animating; no virtual list for rich rows; weak text, IME
  and accessibility story. Good for tools, not for a 25k-line themed UI.
- **iced**: with tiny-skia 54 MB and the highest CPU of the three (rebuilds the widget tree per frame, no virtual list);
  with wgpu it joins the GPU RSS band. Its theming is code, not data.
- **Dioxus native / Blitz**: pre-1.0, no accessibility or IME story we could rely on, and a CSS engine would need a
  browser-grade layout to match the current stylesheets (the thing we are removing).
- **Slint with Skia or FemtoVG**: lower CPU (0.2 to 4 s per run) but +85 to +165 MB; allowed later as an opt-in `--gpu` flag only if a
  measured page is too slow in software.

## 4. Consequences

- The ledger (`docs/native-ui/ledger/`, 1,628 rows) is generated by `tools/rust_ledger/gen_ui_ledger.py` and gated by
  `cargo xtask uiledger`. Phases U1 to U10 follow PLAN.md; the module map is `docs/native-ui/MODULE_MAP.md`.
- Every `.slint` file is compiled into the `vx-ui` crate; a `slint-lsp` live preview is a developer convenience only.
- Software rendering means CPU cost rises with animated area. Glass panels, the hero and grain overlay are the
  expensive pieces; U3 measures them and the RAM and CPU gates in U9 include an idle-CPU limit.
- Slint is GPL-3.0, commercial or the royalty-free desktop licence. **A human must confirm which licence VortexMC
  uses before U1**; this ADR does not decide it. (The repo was MIT then, and is all rights reserved since 2026-11-28; the royalty-free licence requires attribution.)

## 5. Disputed deviations (a human accepts or rejects each)

| # | Deviation | Why | Evidence |
|---|---|---|---|
| D1 | No live backdrop blur: glass panels blur the wallpaper only, not moving content behind them | Slint has no `backdrop-filter`; per-frame blur would cost CPU and RAM | Golden screenshots of `glass-dark` and `glass-light` in `docs/native-ui/golden/` show the current look; the native comparison is made in U3 |
| D2 | Text rasterisation (hinting, subpixel positioning) differs from Chromium/WebKit | Different font engine | Per-pixel tolerance in U9 is for layout, not glyph edges |
| D3 | CSS `box-shadow` with large blur may be approximated | Slint `drop-shadow-blur` support in the software renderer is limited; may fall back to pre-rendered shadow images | **verify in U1** |
| D4 | The 12 woff2 fonts ship as TTF (and static weights if the variable axis is not honoured) | Slint does not read woff2 | Section 2 |
| D5 | Only one locale exists, so the "two locales" in the golden set is one | `vortexmc/ui/js/i18n/` has `en.json` only | `ls vortexmc/ui/js/i18n` |

## 6. What U0 produced

`docs/native-ui/ledger/*.json` (17 kinds including `bridge_call`, which the plan asks for as "every bridge method each
page calls" but its kind list omits), `cargo xtask uiledger {report,check,mark}`, `tools/native_ui/capture_golden.py` and
`docs/native-ui/golden/` (PNG, 64 colours; mock mode with frozen clock; layout x theme x size x page) plus
`golden/interactions.json`, `docs/native-ui/MODULE_MAP.md`, and the spikes in `spikes/native-ui/` (excluded from the Cargo
workspace; each has its own lock file).
