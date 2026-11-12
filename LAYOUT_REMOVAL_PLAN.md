# Layout removal plan

Keep only the original **VortexMC** layout (`vortex`). Nothing here has been executed. Needs approval first.

## Decision needed (backend)
`vortexmc/core/config.py:81,90,111` holds the `LAYOUTS` tuple and the `layout` validator, and `main.py:40-41` the boot query. The rules forbid backend changes without asking. Options:
- **A (recommended): one-line backend edit.** `LAYOUTS = ("vortex",)`. Then an existing config with `layout: "crit"` already fails `_enum` and is replaced by the default on load (proved today by `tests/test_layouts.py:40-43` with the id `netscape`), so the saved-setting fallback needs no new migration code in Python; I add a test with each of the 14 deleted ids. Config `version` stays 7.
- **B: no backend change.** Leave `LAYOUTS` with 15 ids; the UI's `layoutOf()` already maps anything unknown to `vortex`, and the registry has one entry. Old configs keep `layout: "crit"` on disk forever and `preboot.js` would write `data-layout` from it unless fixed. Works, but leaves dead ids in Python.
I will do B first if you want zero backend touch, and flag A as a follow-up.

## What is deleted (14 layouts)
crit, fastclient, lunar, prism, modrinth, curseforge, official, sklauncher, badlion, pcl, atlauncher, gdlauncher, console, minimal.

**Files deleted outright (15):**
`css/layouts/{crit,fastclient,lunar,kit,prism,modrinth,curseforge,official,sklauncher,badlion,pcl,atlauncher,gdlauncher,console,minimal}.css` (~48 KB), including `kit.css`, which only serves lunar, modrinth, badlion, gdlauncher and minimal.

**Code deleted or reduced:**
| Where | Change |
|---|---|
| `js/layouts/registry.js` | 14 entries and their `thumb` data removed; keep the registry shape with the single `vortex` entry, `PIECES`, `SHELL_PARTS`, `validate()` |
| `js/layouts/thumb.js`, `.layout-mini`/`.lm-*` in `css/layouts/base.css` | thumbnails are only for the picker; deleted if the picker goes (below) |
| `pages/settings/layout.js:50-58` | `layoutPicker` removed (one choice needs no picker); the page becomes "Interface": navigation, compact sidebar, title bar, tab order, density, radius, font, motion, transparency |
| `pages/home/info.js:41-60` | crit branch of `changelogCard` removed; signature loses `layout` (caller `home.js:42`) |
| `components/accountmenu.js:27`, `.account-kind`, `.account-text` | `.account-kind` span removed |
| `components/sidebar.js:63` | `.nav-sep` spans removed (`railTip` stays: compact rail and top tabs need it) |
| `pages/home/launch.js:21-23` | `.launch-sub`, `.launch-pick-glyph` removed |
| `components/topbar.js:15-17` + `.topbar-steps` | back/forward buttons removed (only some deleted layouts showed them); confirm none of the vortex layout's tests use them |
| `index.html:58-73` | 16 `<link>`s; keep `layouts/base.css` link only if anything survives in it, else drop and move survivors to `home.css` |
| `css/layouts/base.css` | keep only: `.home-news` rules if used by vortex (they are not: vortex has no `news()`), so likely the whole file goes; survivors move to `home.css` |
| `js/preboot.js:88,119`, `js/mock.js:23,37` | layout regex becomes `vortex` only (or removed under A) |
| i18n `en.json` | `layouts.*` keys (1589-1597, 2707-2720) except those the Interface page still needs; `whatsnew.v108_more_layouts`, `whatsnew.v105_glass_layouts` stay (history of past releases; they describe shipped releases) |
| Docs | README credits for other launchers (check lines near "Import from other launchers" stay: that is the importer, not layouts); `docs/DESIGN.md`, `docs/STATE.md`, `docs/UI_MIGRATION.md` layout paragraphs trimmed; CHANGELOG history stays untouched |
| Tests | `tests/test_layouts.py` (336 lines) reduced to: registry validates, one entry `vortex`, deleted-id fallback (14 params), Settings page; `tests/layoutfx.py` kept for a vortex Home snapshot or deleted if unused; `tools/layout_audit.py` reduced to one layout or deleted; `test_horizon_native_build.py` / `_profiles.py` / `_trust.py` hits are the word "layout" in Rust/build sense: untouched |
| Assets | none layout-specific found; thumbnails are drawn from data, not images |

## What shared code stays
- `js/layouts.js` (`LAYOUT_IDS`, `LAYOUTS`, `layoutOf`, `layoutEntry`), `pages/home/compose.js` (`composeHome`), `home` region tree for vortex, `heroScene().parts.launch` (needed by compose), `css/home.css` (the vortex grid), `css/shell.css` including `--nav-top-h` (top tabs remain a user navigation choice), `css/hero.css` container query.
- Navigation (`nav` sidebar/top), `nav_compact`, `title_bar`, density, radius, font, tabs order/hidden, themes, presets, accent, glass: unchanged. A user who picked "Prism" keeps its `nav: top`, `density: compact`, accent and colours as their own customization; only the arrangement falls back.

## Layout registry after the change (documented in `LAYOUT_GUIDE.md`, written during execution)
```js
// js/layouts/registry.js: the only file that knows which layouts exist.
export const REGISTRY = [
  { id: 'vortex', name: 'VortexMC', hint: 'layouts.vortex_hint', css: '', nav: 'sidebar', density: 'comfortable',
    look: { ... }, home: [ ...regions... ], thumb: [ ... ] },
];
```
Adding a layout later = one registry entry + `css/layouts/<id>.css` (scoped by `html[data-layout=<id>]`) + one `<link>` (or lazy `import` of the module) + the id in `core/config.py` and `preboot.js`. To make that truly one module, execution will move the entry, its css and its hint string into `js/layouts/<id>/{entry.js,<id>.css}` and have `registry.js` import entries from a list; `validate()` and the test stay. The picker reappears automatically when `REGISTRY.length > 1` (hidden for one).

## Fallback migration for saved settings
- Python side (option A): `LAYOUTS = ("vortex",)`; load path `_sanitize` already replaces invalid enum values with the default. No schema bump.
- UI side (both options): `layoutOf(ui)` returns `vortex` for any id not in `LAYOUT_IDS`; `preboot.js` writes `data-layout` only if in the list; boot query `layout=` is ignored if unknown.
- Saved themes/presets: they never contain `layout` (`THEME_RULES`/`PRESET_RULES` do not list it), so nothing to rewrite.
- Session restore (`config.session`) holds routes, not layouts.
- Tests: for each of the 14 ids, write `{"version":7,"ui":{"layout":"<id>","nav":"top"}}`, load via `ConfigStore`, assert layout is `vortex`, nav `top` preserved; browser test opens `?mock=1&layout=<id>` and asserts the Home renders with no console errors and `data-layout=vortex`.

## Order of work (one commit per step)
1. Fallback + tests first (layout id mapped before anything is deleted).
2. Delete layout CSS and `<link>`s.
3. Reduce registry, compose, info/accountmenu/sidebar/launch/topbar branches.
4. Settings Interface page, i18n keys, docs, tests.
5. `LAYOUT_GUIDE.md`; rebuild graph; run suite and `tests/perf_budget.py` before/after (expect ~16 fewer requests, ~58 KB less CSS).

## Risks
- Hidden coupling of shared CSS to layout selectors (`.home-news`, `--nav-top-h`) — covered by the Home structure snapshot for vortex.
- Users with `nav: top` from a deleted layout keep it (intended).
- 9 tests already failing before this work (`release_info` values, docs/STATE.md); I will separate them from new failures.
