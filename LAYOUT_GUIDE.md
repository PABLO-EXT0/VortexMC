# Layout guide

VortexMC ships one layout (`vortex`). The registry exists so another can be added as one self-contained module.

## How it works
- `vortexmc/ui/js/layouts/registry.js` is the only list of layouts. An entry holds: `id`, `name`, `hint` (i18n key), `css` (class on the Home grid, `$css` in region classes), `nav` (`sidebar|top`), `density`, `look` (theme, accent, surfaces, radius applied when picked), `home` (pieces and named regions; `PIECES` lists the pieces),. `validate()` reports mistakes; `tests/test_layouts.py` runs it.
- `js/layouts.js` derives `LAYOUT_IDS`, `LAYOUTS()`, `layoutOf(ui)` (unknown id -> `vortex`), `layoutEntry(id)`.
- `pages/home/compose.js` renders `home` from the entry; the pieces keep all behaviour.
- `html[data-layout]` is written by `preboot.js` before first paint and by `theme.js` after config loads.
- Settings > Layout (`pages/settings/layout.js`) has no layout picker while one layout exists. The second layout adds it: a card per `LAYOUTS()` entry that commits `layout`, `nav`, `density` and `look` (all stay editable).

## Adding a layout
1. Add an entry to `REGISTRY` (or, preferably, move entries to `js/layouts/<id>/` and import them there).
2. Add `css/layouts/<id>.css`; every top-level selector starts with `html[data-layout="<id>"]` or the entry's `css` class; tokens only, no raw colours (a test enforces this).
3. Link it in `index.html` (`css/layouts/` no longer exists; create it).
4. Add the id to `LAYOUTS` in `vortexmc/core/config.py` and to the regex in `js/preboot.js` (a test compares both with the registry).
5. Add the `layouts.<id>_hint` string to `js/i18n/en.json`.
6. Add browser tests for its Home and run `tests/test_layouts.py`.
Never put layout ids in shared components: if a shared piece needs to differ, expose a data field in the entry or a `html[data-layout]` CSS rule inside the layout's own file.

## Removed layouts
crit, fastclient, lunar, prism, modrinth, curseforge, official, sklauncher, badlion, pcl, atlauncher, gdlauncher, console, minimal. Tag `pre-layout-removal` marks the tree before any removal (the old UI is recoverable from it). A saved config naming one loads as `vortex`; all other saved choices are kept.
