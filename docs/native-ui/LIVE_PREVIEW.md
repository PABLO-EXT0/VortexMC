# Live preview: edit `.slint`, see it in about a second, no cargo

**Never run cargo build/test/clippy for UI work** (owner order; `cb.sh` refuses). Edit `crates/vx-ui/ui/*.slint` and look at the preview.
Rust-side changes (new properties filled from Rust, callbacks, i18n keys) still need the orchestrator's integration build.

## Start

```bash
tools/preview.sh --list                              # layouts and pages
tools/preview.sh vortex discover                     # live window on wayland-1 (floated, 1100x760), reloads ~1 s after a save
tools/preview.sh vortex home 1373x853 dark           # size and theme
tools/preview.sh --watch vortex discover             # NO display: PNG /tmp/preview-vortex-discover.png redrawn ~4 s after every edit; Read it
tools/preview.sh --shot vortex discover 1100x760 dark out.png   # one PNG, then exit (4 s, no display, no lock)
```

Agents without a screen to look at should use `--watch` or `--shot` and Read the PNG: it needs no display lock. The live window holds
`/tmp/claude-1000/display.lock` only for the second it takes to float and size it. Close it when done (Ctrl-C).
Needs `slint-viewer` 1.18.1 (`~/.local/bin`; install line printed by the script if missing).

Layouts: `vortex` (default), `crit`, `leather`, `xmcl`, `prism`. Themes: `dark` (default), `light`, `prism` (Prism's grey/blue), `graphite` (what `dark` draws for the `vortex` layout, `STYLE_SHEET.md`); more go in `THEMES` in `scenes.py`.
Entrance animations are off in the preview (`Motion.enter` false), so shots are never mid-fade; load `{"Motion": {"enter": true}}` into a live window to see them.
Pages today: `tools/preview.sh --list` (a `*` page has the right layout chrome and the shared component but some of its text/data is still a placeholder: a layout without its own scene for a page uses the default layout's scene under its own chrome). `crit addons` is the View addons dialog. Horizon pages (`horizon` = runtime with setup steps, `horizon_server` = Dedicated server tab, `horizon_mods` = a Horizon instance's mods with pictures and the build progress; Leather's `horizon` also ends with its Horizon mods list) and the Change icon dialog (`icon`) exist in every layout. Every scene draws from one data set at the top of `scenes.py` (INSTS, MODS, `mod_icon(i)` = a stub picture for a mod's network/jar image); U6 page rows (Horizon) are positioned by `layout_rows`, a port of `pages/snap.rs`. The VortexMC instance page is `instance-<tab>` (plus `instance-horizon`, `instance-icon`). Not covered yet: Skins, Discover per-mod menu / versions modal, Create Game and News (XMCL), Import, Prism edit-instance pages. Add them in `scenes.py`; the doc above says how.

## What it runs

The real `shell.slint` `AppWindow`, so every page, layout shell and modal is the production component. The data comes from
`tools/preview/scenes.py` through `slint-viewer --load-data` (JSON keys are globals: `{"U4": {"route": "home"}}`; bare keys set AppWindow's
own properties, e.g. `"u6-visible": true`). `tools/preview/gen.py` builds `tools/preview/.cache/` (gitignored): copies of `ui/*.slint`
(resynced every 0.3 s while the viewer runs, so the viewer's `--auto-reload` sees your edits) with only `IconSet` stubbed to draw the
Lucide sprite, and the scene JSON.

## Add a page or layout

1. In `scenes.py` write `def mypage(layout): return {...}` returning `{Global: {prop: value}}`; register it in `PAGES` and `LIST`.
2. Find which globals the page reads: the route selector (`U4.route`, `IData.page`, `IData.tab`, `U6Data.page` + `"u6-visible": True`,
   `CritData.*`, `Skin.*`) and then its data (grep the page component in `ui/` for `IData.`/`U6Data.`/...).
3. A row of a model must have every field: `blank("U6Card", key="c1", title="Sodium", ...)` gives a complete row (names use `_` for `-`).
4. Windowed lists (Discover cards, rows) carry their own `x/y/w/h` in the app (Rust lays them out): copy the maths (`cards_grid` in `scenes.py`).
5. Unknown property names in a scene are ignored with a warning (stderr), so a rename never blanks the whole preview.
`PREVIEW_FILL=1 tools/preview.sh ...` fills every unset text/list with its own name as placeholder: noisy, but shows which property a label reads.

## What it cannot do

- Callbacks (clicks do nothing visible unless the component handles them in Slint), timers, Rust-side routing, keyboard shortcuts owned by Rust.
- Real data: network results, mod jars, skins and wallpapers are mock; images are a flat tile. Home's hero artwork and Crit's background are Rust-drawn and blank.
- i18n: text is whatever the scene says. A property no scene sets stays empty.
- Prism's colour icons and block/glyph/ring pictures (IconSet stub returns one flat tile for those).
- Fonts match the app: they are embedded by `shell.slint` itself (`../assets/fonts`).
- Theme presets: Theme/LayoutTheme colours are the Slint defaults (the default dark theme) unless a scene sets them.

## Before/after screenshot

```bash
tools/preview.sh --shot vortex discover 1100x760 dark /tmp/before.png   # edit, then:
tools/preview.sh --shot vortex discover 1100x760 dark /tmp/after.png
# or of the live window:  grim -g "$(hyprctl clients -j | jq -r '.[]|select(.title=="VortexMC" and .class=="")|"\(.at[0]),\(.at[1]) \(.size[0])x\(.size[1])"')" /tmp/live.png
```
