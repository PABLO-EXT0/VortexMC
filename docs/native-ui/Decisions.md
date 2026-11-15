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

## 2026-11-15 U5 (Instances and Instance page)

- **Pictures that the webview got over HTTP.** Options: start the UI server in native mode; add a native client for the backend's
  picture endpoints; read the files. Chosen: read them. Mod icons through `vx_content::mods::icons::jar_icon` (the backend's own
  reader), screenshots from `instances/<id>/minecraft/screenshots/<name>`, decoded to 64 px / 480 px on two worker threads into
  bounded LRUs. Why: the native window has no server (that is the point of the port), the backend stays unchanged, and the reader that
  looks inside untrusted jars stays the one already hardened. New dependencies in `vx-ui`: `vx-content` (a workspace crate),
  `image` (png, jpeg, gif, webp: already in the lock through Slint, adds jpeg encode for the thumbnail copy), `base64` (in the lock),
  `libc` on Unix (zone offset; `time` could not read it in a multi-threaded process).
- **One generic row list, form list and form dialog in Slint instead of a screen per tab.** Options: hand-draw each of the 33 modules;
  three generic components fed by the headless models. Chosen: generic. Why: the models already decide every string and rule, and
  eight tabs of near-identical sheets would have been 5x the Slint with 5x the drift. Cost: menus open as a button list in the dialog
  layer, not as a popover next to the button (placement is the kit's `float`, to be wired in U9).
- **Pieces of other phases the instance page needs were written inside U5, not waited for**: severity words, fix and undo, safe-mode
  confirmation (health.js, safemode.js: U7), instance/world removal wording (removal.js: U6), the risk dialog (risk.js: U8), the
  launch-steps/clock/failure model of the overview's "now" panel (home/status_panel.js: U4). Same wording and call order as the JS;
  their ledger rows stay with their phases for them to mark or reuse.
- **`lazy.js` is `n/a`**: it only splits JavaScript chunks.
- **Import menu is a hook** (`pages_u5::IMPORT`) because the wizard, zip and modpack-file flows are U6's; until it is set the menu
  names the entries and nothing opens. Chosen over routing to a page that does not exist.
- **Rows left `todo`** (nine, listed in U5-NOTES.md) rather than marked `done` with a stub: transfer sheet and version dialog are U6's
  screens, wallpaper/import-look need the native file dialog, viewer zoom/pan/copy/wallpaper are not built.
- **The tab is not written into the URL** on a tab change: the router has no `replace`, and a navigation would rebuild the page.

## U7 (Settings, Design, Security, Perf, Updates, data folder) - 2026-11-15

- **One sheet model for every U7 page** (`u7::Fld`, drawn with U5's `FormList` in `ui/settings.slint`) instead of a hand-drawn
  screen per subpage. Options: draw each of 11 settings subpages, Security, 14 gallery tabs and Theme Lab by hand; one generic
  sheet fed by headless builders. Chosen: the sheet. Why: the builders hold every string, enable rule, config key and call (all
  tested without a window); the same widgets as the instance settings keep behaviour and look consistent. `FormList` became
  exported, `IField` gained `swatch`/`flags`/`icons`, and one new row kind (`actions`: a title, a sub line and small buttons) draws
  preset rows, tab rows, Java rows, usage rows and audit rows.
- **No native file dialog and no drop zones yet**: background, skin, cape, flat picture, preset and theme import are a path box
  (type or paste a path, Enter). Options: add a file-dialog crate (`rfd`, pulls GTK/portal on Linux) for one box each; the path box.
  Chosen: path box, same checks after reading (size, PNG only, skin 64x64/64x32, cape 64x32, flat up to 2048, background up to
  10 MB; contrast guard before importing a theme or preset). Why: no new dependency, the checks and messages are the JS ones; the
  dialog and drag-and-drop belong with U9's input pass.
- **Theme editor is a dialog, not a side panel.** The JS panel sat beside the live page so every change showed on it. The native
  dialog covers part of the window but every change still repaints the whole window (`repaint`), closing without saving puts the look
  back (the dialog's `on_close` hook, shared with Escape), Save / Save as new / Reset behave as in `theme_editor.rs`. Marked `done`
  with this note, not `disputed`: behaviour is identical, only the placement differs.
- **Sliders save on release, not while dragging.** The JS previewed a drag (`preview()`) and saved on release. The Slint slider
  reports the committed value only, so the window changes on release. Behaviour (stored value, persistence) is identical.
- **Design gallery = sheets, not a pixel gallery.** The widget pixel gallery already exists as U2's `gallery.slint`. The `#/design`
  page keeps its 14 tabs, the theme and surface preview (not saved, undone on leave) and the same block titles and notes; tokens
  are read live with real contrast numbers, the dialog and toast samples open real dialogs and toasts. The 19 `pages/design/*` rows
  are `done` with this note.
- **`store.select` rows**: the ledger regex counted `java.js:30` and `sections.js:45` as `select` controls; they are
  `store.select(...)` subscriptions (reload the Java list when an install finishes, redraw live sections on a look change). Both are
  implemented (`java_installs_done`, `look_key`) and tested; the rows say so.
- **Run setup again** restarts the onboarding and opens the wizard through `pages_u7::WIZARD` (a hook, like U5's `IMPORT`), because
  the wizard is U4's screen.
- **Rows left `todo`** (four): drag-to-reorder of presets and tab rows (the Move up / Move down buttons do it), Alt+Up/Down on a
  preset row, and hover-preview of a preset or theme (the sheet has no per-row hover or key events yet; U9).
- **The OS "reduce motion" setting is not read** (treated as off): the JS read `prefers-reduced-motion`; there is no portable read
  here, and the app's own switch still works.
- **Crit's regrouped settings pages** (`groups` / `alias` arguments of `settings.js mount`) are not ported: every layout uses the
  default grouping.
