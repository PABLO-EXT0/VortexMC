# Layout guide

VortexMC ships three layouts: `vortex` (its own), `prismlayout` ("Prism Layout", `js/layouts/prismlayout/`, spec in `docs/layouts/prism/`) and `xmcllayout` ("XMCL layout", `js/layouts/xmcllayout/`, plan in `XMCL_LAYOUT_PLAN.md`, credits in `docs/layouts/xmcl/`). The registry lets another be added as one self-contained module.

## How it works
- `vortexmc/ui/js/layouts/registry.js` is the only list of layouts. An entry holds: `id`, `name`, `hint` (i18n key), `css` (class on the Home grid, `$css` in region classes), `nav` (`sidebar|top`), `density`, `look` (theme, accent, surfaces, radius applied when picked), `home` (pieces and named regions; `PIECES` lists the pieces), and optionally `shell`. `validate()` reports mistakes; `tests/test_layouts.py` runs it.
- `js/layouts.js` derives `LAYOUT_IDS`, `LAYOUTS()`, `layoutOf(ui)` (unknown id -> `vortex`), `layoutEntry(id)`.
- `pages/home/compose.js` renders `home` from the entry; the pieces keep all behaviour.
- `html[data-layout]` is written by `preboot.js` before first paint and by `theme.js` after config loads.
- Settings > Interface (`pages/settings/layout.js`) shows a card per `LAYOUTS()` entry while there is more than one. Picking one saves `layout`, `nav`, `density` and `look` (all stay editable) and reloads the app.
- `shell` (optional): `() => import('./<id>/index.js')`, a module exporting `mount({ pages, view })`. `app.js` calls it after boot, before the first page. The shell draws its own chrome around `#view`, may move VortexMC's top-bar tools into it, and may replace entries in `pages` (app.js's own copy of `ROUTES`) to supply its own page modules. If it throws, `data-layout` is set back to `vortex` and VortexMC's shell is used. Home (`#/`) must stay reachable.

## Adding a layout
1. Add an entry to `REGISTRY`: put it in `js/layouts/<id>/entry.js` and import it there (as `prismlayout` does).
2. Add `css/layouts/<id>.css`; every top-level selector starts with `html[data-layout="<id>"]` or the entry's `css` class; tokens only, no raw colours (a test enforces this).
3. Link it in `index.dev.html` and run `python tools/build_ui.py`.
4. Add the id to `LAYOUTS` in `vortexmc/core/config.py` and to the regex in `js/preboot.js` (a test compares both with the registry).
5. Add the `layouts.<id>_hint` string to `js/i18n/en.json`.
6. Add browser tests for its Home and run `tests/test_layouts.py`.
Never put layout ids in shared components: if a shared piece needs to differ, expose a data field in the entry or a `html[data-layout]` CSS rule inside the layout's own file.

## Removed layouts
crit, fastclient, lunar, prism (the old Home arrangement; Prism Layout is a new layout with the id `prismlayout`), modrinth, curseforge, official, sklauncher, badlion, pcl, atlauncher, gdlauncher, console, minimal. Tag `pre-layout-removal` marks the tree before any removal (the old UI is recoverable from it). A saved config naming one loads as `vortex`; all other saved choices are kept.
