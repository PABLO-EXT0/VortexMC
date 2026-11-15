# Native UI: decisions taken without the user

Each entry: date, phase, what, options, choice, why. Written by the sessions that had to decide while the user was away.

## 2026-11-15, U3

**1. Glass textures are half resolution and made from the backdrop with the scrim already over it.**
Options: full-resolution blur; half; per-panel blur of the live frame. Chose half resolution (1100x800 window: 0.88 MB backdrop + 0.88 MB blurred, 1.76 MB total; 1400x900: 2.5 MB). Why: the blur is soft anyway, RSS is the point of the port, and a panel clips a slice of the one texture (`source-clip-*`). The panel tint, edges and sheen are drawn on top, so changing glass opacity only changes a colour, not a texture.

**2. The layout registry is data generated from the JS, not retyped.**
Options: hand-write the five entries in Rust; embed the JS; generate JSON. Chose `crates/vx-ui/data/layout_registry.json` plus `data/gen_layout_registry.mjs`; a unit test regenerates it with Node (when Node exists) and compares, so the two cannot drift while `vortexmc/ui` exists. Why: no feature loss by typing mistakes; at U10 the JSON becomes the source.

**3. Golden comparison method for the chrome.**
The goldens are webview screenshots of whole pages; U3 owns only the chrome. The test (`crates/vx-ui/tests/golden.rs`) renders the shell headless with the software renderer and compares, for each region the chrome owns (rail, top bar, status line), the most frequent colour (translucent glass: the mean colour) with the golden, tolerance 14/255 per channel (glass 40). Text, icons and page content are not compared (pages arrive in U4+). Why: pixel diffs of text would only measure font hinting; panel fills, geometry and theme colours are what a layout x theme matrix can prove. Measured numbers: `docs/native-ui/U3-NOTES.md`.

**4. Dev dependency `png` (already in Cargo.lock through Slint's image stack).** Needed to read the 64-colour golden PNGs and write the native renders. Test-only.

**5. Chrome geometry that differs from my first guess was taken from the goldens, not from the JS alone.** VortexMC and Crit: rail runs the full height, the bar sits beside it. Leather: one 48 px bar across the window above the rail. Prism: a 38 px toolbar across the top, news bar and status line (52 px) at the bottom. XMCL: 80 px rail full height, 30 px system bar beside it, bar and rail filled with `--bg`.

**6. Theme crossfade (theme.js `crossfade`, 220 ms) is a colour animation on the chrome instead of a View Transition.** Slint globals cannot animate, so the consuming components animate their `background` and text colours with `--dur-3` (0 under reduced motion). Page bodies built in later phases must animate their own colours the same way; this is in `U3-NOTES.md` for the next sessions.

**7. A layout switch is instant, only the compact rail slides.** The webview says "layout never animates"; `dur-rail` is 0 on a layout switch and `--dur-4` otherwise.

**8. Layout page bodies stay with the pages.** The ledger gives 62 `layout/*` rows, 107 `bridge_call` rows and 19 `dialog` rows to U3, but most are page modules of a layout (Prism browse/instance/saves/..., Crit accounts/addons/instances/skins/..., XMCL create/instance/tasks, Leather home/horizon). They draw page content, need the kit and the pages' backends, and would be wrong to write twice. They stay `todo` in U3 (not re-phased, not weakened); the owner of the page (U4 Home/Accounts/Skins, U5 Instances, U6 Discover/packs, U7 Settings) should build each layout's variant of its page and mark the rows. `cargo xtask uiledger check --upto U3` therefore still fails on these rows; the list is in `U3-NOTES.md`.

**9. The theme editor panel and the Theme Lab page body are U7's.** U3 ships the model (`theme_editor.rs`: modes, surfaces, guard, save, reset, names, token table) with tests; the panel is made from the kit's sliders, segmented controls and select, which U2 builds in parallel. Ledger rows `component/components/theme_editor*.js` and `page/themelab` stay `todo` with that note.

**10. Preset ids.** `save_preset` in Rust makes `u-<base36 seed>` (any id the Python rules accept: `^[a-z0-9][a-z0-9-]{0,39}$`). Imported files get their content-hash id from the backend's `import_preset` (frozen); the native UI calls it, it does not re-implement `add_record`.

**11. `Theme::apply` now runs the whole colour pipeline.** U1's `apply` set attributes and a few inline variables; U3 adds `apply_look` (colorcore `css_vars`: palette after tint, warmth, border strength, overrides, accent fill, backdrop tones, glass numbers, `data-surface`, `data-glass`). It also fixes two evaluator gaps found by the golden test: `color-mix(... calc(var(--glass-a1) * 100%) ...)` (glass fills resolved to nothing) and `html:is([data-layout=a], [data-layout=b])` selectors (the `--cr-*` and `--lc-*` tokens were never declared for a layout).

## 2026-11-15 U2 (widget kit)

- **Dates and relative time without ICU.** Options: add an ICU/`icu` crate (large), hand tables for en only, hand tables for all 40 locales.
  Chosen: English month names for `en*`, numeric d.m.y elsewhere, English "N min. ago". Why: no new dependency and no RAM for locale data; wrong only for
  non-English date wording. Revisit in U9/U10 if a locale review objects.
- **Sound output without an audio crate.** Options: `cpal`/`rodio` (new dependency, ALSA/CoreAudio link), system player command, no sound.
  Chosen: synthesize PCM, write a temp WAV and run the first available system player on a thread. Why: no dependency, zero cost until a cue plays.
- **`dom.js` row.** Options: `disputed` (needs a human) or `n/a`. Chosen: `n/a` with reason, since the hyperscript helper has no counterpart in a declarative UI.
- **Theme global split.** `Theme` moved to `ui/theme.slint` (re-exported from `shell.slint`) so kit and gallery can import it without a cycle; ~20 tokens added.
- **Radio is its own component** (Slint needs a constant accessible role), and `Check` is checkbox only.

## 2026-11-15, U4 (Home, Accounts, Skins, Onboarding)

- **PNG and base64 in `vx-ui`.** Options: let the toolkit decode skins (needs its image feature and no pixel access), a new `image` crate, `png` (already in the lockfile for the golden test). Chose `png` as a normal dependency plus `base64` (also already in the lockfile). Why: the rasteriser and the face/flat figure need the pixels, and the backend sends skins as base64 PNG; nothing new is compiled.
- **The 3D skin viewer is the JS CPU rasteriser ported, not a new engine.** `soft_raster.js` is already a software rasteriser into a canvas, so the native port is the same maths into an RGBA buffer shown as a Slint image (ADR 0001: no GPU context). The CSS-3D box model (`skinviewer.js`) is the webview's fallback and the model pool (`model_pool.js`) exists to share GL contexts; both are `n/a`. Reduced motion draws one still frame instead of the CSS fallback. Alternative considered: wgpu (100+ MB per the ADR spike).
- **Page outlet and dialogs live in `pages_u4.slint`, not in a shell-wide host.** Options: build the shell's dialog/toast/menu hosts now (touches U1/U2 files and would collide with U5-U7 working in parallel), or keep U4 self-contained. Chose self-contained: one `U4` global, one `PagesU4` outlet, dialogs over the content area. Cost: dialogs do not cover the title bar and rail; toasts are queued in `Core::toasts` but not drawn. A shell-wide host should replace the layer later; the controller calls (`toast`, `open_confirm`) are the only places to change.
- **Skin file picking uses `VORTEXMC_SKIN_FILE` until the file dialog (`rfd`) is added.** Options: add `rfd` now (new dependency, portal backend, not decided in a phase prompt), leave Choose PNG dead. Chose an environment variable so the whole apply path is testable and the button works for testing; the dependency choice stays with the phase that adds dialogs. The file checks and their copy are the final ones.
- **Copy code shows the hint, not the clipboard.** `login.js` falls back to the toast "select the code and copy it" when the clipboard is unavailable; the native build has no clipboard crate yet, so it always takes the fallback path. The code is selectable text in the dialog.
- **`rust_path` of a U4 row is the logic module; the window files are named in the row's notes.** The checker wants one existing path per row.
- **Layout arrangements of Home other than Vortex are not drawn.** `compose()` is data-driven and tested for all five layouts, but one Slint arrangement exists. Why: each arrangement is a page-sized component and the golden shows only Vortex for Home in most themes; the rows stay `todo` (list in U4-NOTES.md) rather than being weakened.
- **Sound cues of the hero go through the existing `Sfx` global** (the engine of U2 decides by `ui.sound`, volume and Lite), so no second sound path exists.
