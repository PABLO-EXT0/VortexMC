# VortexMC STATE (after M1)

## Done
- M0: pywebview window, thin bridge, UI shell, config/paths/logging/secrets/events/tasks, tests.
- M1: full Appearance in Settings. 3 base themes + 6 presets, accent (picker, hex, swatches), export/import theme JSON, sidebar/top tabs, reorder (drag + arrows) and hide tabs, density, corner radius, font, background image with blur/dim, reduced motion, reset. All restored at first paint.

## Run / test
- `python -m vortexmc [--debug] [--home PATH]`; `pytest` (needs node for JS checks, skipped if absent).
- UI-only: serve `vortexmc/ui`, open `/?mock=1` (js/mock.js must implement every Api method; a test enforces it).

## Conventions
- Bridge: every Api method is `@bridge` -> `{ok,data}|{ok:false,error:{code,message,details}}`; JS `api.x()` unwraps/throws ApiError. Api holds state only in `_`-prefixed attrs; group methods in mixins (`api_appearance.py`). Tests require each Api method be called from UI JS and vice versa (regex `api.name(`; do not write that pattern in comments).
- Long work: `ctx.tasks.start(name, fn(task))`; `task.update(progress, msg)`, `task.check_cancelled()`; JS gets `task` events (store.tasks, topbar tray).
- Python->JS events: `ctx.bus.emit(name, data)` -> `window.__vx_emit`; JS `on(name, fn)`.
- UI served by `core/uiserver.py` on 127.0.0.1; `/media/<name>` serves `backgrounds/`, generated names only. No localStorage.
- Appearance: `main.boot_query` -> URL -> `preboot.js apply()` (also used live via `theme.js applyTheme`). New setting: config DEFAULTS + SCHEMA, boot_query, preboot, mock UI_DEFAULTS. JS changes go through `theme.js`: `preview` (no save), `commit` (debounced save), `adopt` (config from backend).
- `ui.colors` holds token overrides (COLOR_KEYS -> `--key`) and is replaced whole, never merged. Presets live in `presets.js`; the active card is derived, not stored. Theme file format: `{format:"vortexmc-theme",version:1,name,theme,accent,colors,density,radius,font}`.
- `replaceChildren` prints null as text; `h()` skips it. Filter first (test enforces).
- Config secrets: env > .env > config.local.json; UI only sees booleans. Files stay under ~400 lines (test enforces).

## File map
vortexmc/{main,api,api_appearance,api_util}.py; core/{paths,config,secrets,events,tasks,logging_setup,context,osutil,uiserver,errors}.py; services/appearance.py
ui/: index.html, css/{tokens,base,components,settings}.css + themes/{light,amoled}.css, js/{app,api,mock,store,router,routes,presets,theme,preboot}.js, js/components/{dom,icons,states,toast,sidebar,tasks,controls}.js, js/pages/{home,instances,discover,accounts,settings}.js, js/pages/settings/{theme,layout,background}.js
tests/: conftest + paths/config, secrets, events/tasks, api, ui_wiring, js_store, appearance

## Known gaps / untested
- Real window run only on Linux with pywebview 6.2.1 + Qt, offscreen: window kwargs, js_api, `evaluate_js` from threads, settings clicks all work. WebView2 (Windows), Cocoa, GTK not run.
- File pickers (theme import, background) and native drag tested in Chromium via Playwright only, not inside a webview. Large images over the bridge not timed.
- Font options use installed fonts, so they vary by OS. Linux/macOS open-folder only branch-tested.
- No asyncio loop yet (add a background loop in core when M2 downloader lands). httpx not in requirements yet.

## Next: M2
Mojang manifests, downloader, Java manager, vanilla instance create + launch (offline account) with live console. Verify Mojang and Adoptium endpoints first.
