# UI audit: visual bugs, inconsistencies, slow interactions

Baseline commit 48f68aa. Method and its limits, stated first:
- `tools/ui_qa.py` could not run: it needs Playwright and this machine has neither the Python package nor Chromium (`requirements-dev.txt` pins `playwright==1.63.0`; install with `pip install -r requirements-dev.txt && playwright install chromium`). Instead I served `vortexmc/ui` with the app's own `UIServer` and drove the built-in browser pane in mock mode (`/?mock=1&seed=1&splash=0`) at 1100x800.
- What was measured there: all 20 route/section combinations at 1100 px for horizontal overflow, off-screen elements, raw `undefined`/`NaN`, skeletons left behind (all clean), DOM size, section switch time, resource count. Visually inspected: Settings > Appearance, Settings > Layout, Home.
- **Not done:** the 3-width x 4-theme screenshot sweep, 900 and 1400 px, other themes, and saved screenshot files (the browser pane cannot write images to disk). Real WebView2/WebKitGTK, GPU numbers and `tests/perf_budget.py` were not run. Re-run `python tools/ui_qa.py crawl` after installing Playwright to fill the gap. Findings below marked (code) come from reading source, not from seeing the symptom.

## Ranked list (Settings first)

### High
1. **Settings > Layout is a 2,367 px page of 15 near-identical cards** (measured; `pages/settings/layout.js:50-58`, `css/layouts/base.css:11-27`). It buries the controls people actually use (navigation, density, radius, font) under the layout picker. Disappears with layout removal; the remaining controls need a proper "Interface" page.
2. **Settings > Appearance stacks Presets above Theme above everything** (1,522 px; `settings/sections.js:62`, `settings/presets.js`). The six built-in presets are tall rows with an "in use / Use" button each; the page's one real question (pick a look) has no focal point. DESIGN.md already lists it as P1 "left for later" (card grid).
3. **Settings is split by feature, not by task.** Look is spread over Appearance, Layout, Home (splash, scene, skin source, background) and Motion; a theme change touches three pages (`sections.js:60-75`). Home subpage mixes startup switches, skin and background (`sections.js:63`).
4. **Settings rows: `1fr 1fr` split wastes space and misaligns** (`css/settings.css:40-49`). Labels and controls each get half the width; at <=1000 px the row collapses to one column, so at the 1100 px default window a long hint wraps over several lines beside a lone toggle.
5. **Layout machinery makes every page more expensive than it needs to be.** 16 layout stylesheets are always loaded (57.7 KB over the wire) and every shared rule is shadowed by `html[data-layout=...]` overrides (`index.html:58-73`). 65 stylesheet links and 250 requests at start (measured), no bundle (`index.html:112`).
6. **Start-up and bridge polling** (`js/api.js:49`): `setInterval` every 40 ms until the bridge exists, plus a 50 ms poll per missing method (`api.js:68`). Rules require waiting for `pywebviewready` only.

### Medium
7. **Duplicated colour sources.** 111 raw colours in `js/layouts/registry.js` (die with the layouts), 72 in `js/color_core.js`, 22 in `js/presets.js`, 4 in `js/theme_audit.js`; the same neutrals again in `css/themes/*.css` (kept in sync by a test, not by construction). Rules ask for one tokens file.
8. **Settings search builds every subpage on first use** (`settings.js:56-57`): all 11 sections are constructed (storage alone reads disk usage, trash and Java lists) just to index labels. First keystroke is the slowest interaction in Settings (not timed; code).
9. **Section switch is cheap but not free after first open:** 31-58 ms in the pane (Storage 58 ms, Layout 41 ms), measured including entrance. Fine; the cost is first-visit build, not switching.
10. **Arbitrary delays:** `settings.js:82` waits a fixed 450 ms before scrolling to `?focus=`; will miss on slow machines and wait on fast ones.
11. **Unknown route behaves as a dead end:** `#/home` shows "Page not found" with no nav highlight (seen; harmless but the doc and links should only use `#/`).
12. **Settings nav column squeezes at small windows:** at 800 px the index takes ~1/3 of the width before the container query switches layout (`css/settings.css:29-30`, seen in the first screenshot).
13. **Per-second timers on pages** (`pages/instances.js:118`, `pages/home/side.js:92`, `pages/instance/header.js:59`, `pages/home/status_panel.js:39`): they check `document.hidden` but not "page not shown" for the tabbed pages that stay mounted hidden (`pages/instance/*`, see DESIGN.md P6); wake-ups continue while the tab is hidden inside the page (code).
14. **Home is 1,731 px tall at 1100x800** with the update banner, hero, changelog, stats, servers and a side column; the hero column alone fills the first screen (seen). The Launch bar is below the fold only at 600 px high, but the quick row and "Add an instance" are tiny chips under it.
15. **Hero figure still costs 51-74% of a core on software WebGL while awake** (docs/DESIGN.md P9 measurement, `hero/*`); no real GPU number exists.
16. **Layout cards use a different state model** (`aria-pressed` buttons in `role=list`, `css/layouts/base.css:11`) from the rest of Settings' `choiceCards`/segmented controls (`components/controls.js`). Goes away with layout removal.

### Low / consistency
17. **Mixed button construction:** 196 hand-written `h('button', {class: 'btn ...'})` vs 123 via `button()`/`iconButton()` (docs/UI_INVENTORY.md P0 count; the redesign should converge on builders). Example in `pages/settings/layout.js:36-41`.
18. **Two sets of accessible-name strings built by concatenation** (`pages/settings/layout.js:40`: `${hide} ${label}`), which will break non-English.
19. **Nine font choices, three of them (humanist, geometric, rounded, serif, mono) not documented in DESIGN.md** (`config_rules.FONTS` vs docs listing four); verify which are vendored/real.
20. **Design gallery at `#/design` has 17 tabs that scroll at 1100 px** (docs/DESIGN.md P9 item 3) and ships to users.
21. **`topbar-steps` back/forward buttons exist in every layout's DOM and are display:none except in some layouts** (`components/topbar.js:15-17`, `css/layouts/base.css:4`).
22. **`changelogCard(layout)` branches on a layout id** (`pages/home/info.js:41-44`) and `.account-kind`, `.nav-sep`, `.launch-sub` render hidden in every other layout (`css/layouts/base.css:39`): dead DOM after removal.
23. **No per-page accent override** (required by the rules) and no JSON import/export for tokens beyond `.vortextheme.json` (exists) — see DESIGN_DIRECTIONS.md.

## Slow interactions (measured, mock backend)
| Interaction | Time | Note |
|---|---|---|
| Section switch in Settings | 31-58 ms | includes entrance; Storage slowest (58) |
| Route change, cold | ~80 ms | docs/UI_MIGRATION.md P9; not re-measured here |
| Start: requests / decoded size | 250 / 1,249 KB | measured here; P9 reported 199 / 1,007 KB, so +25% since |
| Layout CSS share of that | 57.7 KB, 16 requests | all removable except `layouts/base.css` bits |
| First paint / usable | 144 / 556 ms | P9 figures, not re-measured |

## Suggested fix order
Layout removal (1, 5, 16, 21, 22) -> tokens consolidation (7) -> Settings information architecture and rows (2, 3, 4, 12) -> bundling and bridge wait (5, 6) -> Settings search/laziness (8, 10) -> Home density (14) -> builder convergence (17, 18).
