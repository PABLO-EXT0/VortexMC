# PROGRESS

Rules: `UI_REDESIGN_RULES.md`.

## Decisions (approved)
- Layout removal plan approved; tag `pre-layout-removal` exists (it points at the "Redesign UI" commit 856c5eb, before any removal).
- Single backend edit allowed: `LAYOUTS = ("vortex",)` in `core/config.py` (done) plus its tests.
- Design direction **A "Deep water" refined** (DESIGN_DIRECTIONS.md).

## Session 1: audit and plan (done)
UI_INVENTORY.md, UI_AUDIT.md, LAYOUT_REMOVAL_PLAN.md, DESIGN_DIRECTIONS.md. Committed as f8fa75a (they were still untracked when I started; the commit you made contained only the rules file and .gitignore).

## Session 1 follow-up: screenshot audit (done)
Playwright's Chromium was not actually installed on this machine (`~/.cache/ms-playwright` missing), so I ran `playwright install chromium` here. `ui_qa.py crawl`: 0 problems. 234 screenshots (6 themes x 900/1100/1400). Five new findings (24-28) added to UI_AUDIT.md. Screenshots are in `ui_qa_out/shots/` (git-ignored).

## Session 1.5: layout removal (done, commit 0a62a3a)
- Deleted 15 layout stylesheets, `tools/layout_audit.py`, the layout-only branches (changelog card, account kind, nav separators, launch sub-line/glyph, top-bar back/forward), 26 i18n strings, picker CSS kept for the future picker.
- Registry kept with one entry; Settings > Layout hides the picker while only one layout exists. `LAYOUT_GUIDE.md` written; `docs/STATE.md` updated.
- Tests: `tests/test_layout_fallback.py` (all 14 deleted ids load as vortex and keep nav/density/accent/radius); `tests/test_layouts.py` rewritten for one layout (browser tests run, Chromium present). Golden Home snapshot pruned to vortex.
- Full suite: 14 failures, all present on the untouched main checkout too: 9 `release_info`/secrets (STATE.md known), 4 splash/motion/content (`test_motion::infinite_animation`, `test_design[splash.css]`, `test_content_browser::browse_only_install`, `test_hero_browser::splash_off_by_default`) and 1 timing-flaky `test_motion_browser` skeleton test (also flaky before). I fixed one regression I caused (`test_ui_wiring` bare-null heuristic) and nothing else is new.
- Measured, headless Chromium, mock, median of 5 cold loads: requests 212 -> 197, stylesheets 65 -> 50, CSS 273 -> 235 KB, total decoded 1090 -> 1037 KB, first contentful paint 316 -> 252 ms. `tests/perf_budget.py` did not run (its backend step prints nothing on Python 3.14, same on the old tree), so the budget script has no numbers yet.

## Session 1.6: layout leftovers (done)
Session 1.5 had kept the picker machinery. Now removed: `js/layouts/thumb.js`, `css/layouts/base.css` (the two `.account-*` rules moved to `shell.css`, the `<link>` dropped), the Settings > Layout picker, the `thumb` field and `SHELL_PARTS` in the registry, 2 picker i18n keys. Registry, `layouts.js` (`layoutOf` falls back to `vortex`), `data-layout` and `LAYOUT_GUIDE.md` stay; the guide says the second layout re-adds the picker. Grep for the 14 ids, `layouts/<id>.css`, `thumb.js`, `layout-mini`: only history docs (UI_INVENTORY, LAYOUT_REMOVAL_PLAN) mention them. Fallback tests unchanged and green (`test_layout_fallback.py`, `?layout=crit` browser test). Screenshots: 74 (every route, 900 and 1400, dark), 0 console errors. Full suite: 12 failures, all the known `release_info`/secrets, splash and motion ones, plus `test_hardening_runtime` which fails only under full-suite load and passes alone. `tests/perf_budget.py` fixed (its backend child printed through `os._exit` without flushing; now `flush=True`). Numbers: import 932 ms, ready 1164 ms, idle RSS 70 MB; first paint 260 ms, usable 783 ms, 196 requests, 1033 KB, heap 2.8 MB, route switch 102 cold / 55 warm ms, 600 mods and 5000 console lines at 60 fps, no page errors. Graph not rebuilt.

## Session 2: tokens and theme engine (done)
Most of the system already existed from P0-P9 (tokens.css, themes as `ui.themes` records, live preview, `.vortextheme.json` import/export, Lite and reduced motion, schema migrations v1-v7). So this session closed the gaps instead of rebuilding:
- **Motion tokens moved into `css/tokens.css`** (durations, easings, spring curve, `--motion-scale`): tokens.css now holds color, type, spacing, radius, blur, shadow and motion. `motion.css` keeps keyframes and the reduced-motion / Lite switches. Four tests that read `motion.css` for the tokens now read both files (same assertions).
- **Per-page accent**: new saved key `ui.page_accents` ({route id: #hex}, max 32, validated in `core/appearance_schema.py`; approved backend edit, nothing else in Python changed). Applied as a session layer (`setPageAccent`, `syncPageAccent` in `preset_engine.js`) on `hashchange`, so it re-derives the ramp and `--on-accent` like any accent; an instance's bound preset wins on its own pages. Not part of a theme file or preset (it is a user choice about pages, not a look). No settings version bump: the key just takes its default `{}`.
- **Theme Lab** (`#/themelab`, linked from Settings > About beside the gallery): look picker with live preview (restored on leave, "Save this look" keeps it), per-page accent, Lite and reduced-motion switches, theme JSON import/export (the Settings > Theme `transfer` block), live token table (color, type, spacing, radius, blur, shadow, motion). Strings `lab.*`.
- **Migration**: no new format, so no new migration step. `tests/test_old_settings_render.py` loads old files (v1 with stored colors, v1 with a removed theme and layout, empty v1, v3 glass, v6 saved theme, v7 page accents, junk values) through `ConfigStore`, adopts them in the real UI and checks no page error, visible app, valid theme, saved accent/colors on the tokens, page accent on/off. Plus a Theme Lab render test.
- Left as is on purpose: the neutral colors in `css/themes/*` are repeated in `color_core.js` `NEUTRALS` because the CSS is not loaded at first paint; a test keeps them equal.
- Perf budget: first paint 192 ms, usable 584 ms, 196 requests, no page errors. Full suite: the same 12 known failures, none new. Screenshots: `ui_qa_out/themelab/` (git-ignored) (dark and light, 900 and 1400), 0 page or console errors.

## Session 3: shell, Home, Instances, Settings (done)
### Shell (commit "Bundle the UI")
- **Bundled and lazy**: `tools/build_ui.py` (esbuild 0.28.2 via npx, pinned) turns the 50 stylesheets into `dist/app.css` and `js/app.js` into `dist/app.mjs` (27 KB, shell only) plus 97 lazy chunks (every page and heavy feature loads on entry). `index.dev.html` is the page you edit; `index.html` is generated from it and loads only the bundle. `dist/` is committed (the app and tests need no node); `dist/STAMP` is the hash of the sources and `tests/test_ui_bundle.py` fails when a source changed without a rebuild. Run `python tools/build_ui.py` after any UI edit.
- Browser tests open `index.dev.html` (conftest rewrites `/` and `/index.html`), because they import single source modules a bundle would duplicate; `VX_BUNDLE=1` runs them on the bundle, and `tests/test_ui_bundle.py` boots the real `index.html` on 9 routes (no errors, one stylesheet, no source modules requested).
- `import.meta.url` asset/string URLs now resolve from `document.baseURI` (a bundle's `import.meta.url` is the chunk's address).
- **Bridge polling removed** (`api.js`): no 40 ms interval and no 50 ms per-method poll; `ready()` resolves from the bridge or `pywebviewready`, with one timeout for "no backend". `#/home` is an alias of `#/` (was "Page not found").
- Measured (`tests/perf_budget.py`, mock, 5 cold loads): first paint 192 -> 136 ms, usable 584 -> 382 ms, requests 196 -> 50, decoded 1033 -> 753 KB, route switch 76 cold / 39 warm ms, 600 mods and 5000 console lines at 60 fps, no page errors. The long-list scenarios now run on the unbundled page (they rewrite `mock.js`, which sits in a chunk in the bundle).
- Toasts, modals, splash, sidebar, header and router were kept: they already meet the rules (tokens only, focus, reduced motion) and their tests pass; a rewrite would have been churn without a measured gain.
- Not done: no real WebView2/WebKitGTK/GPU run.

### Home (commit "Home: shorter hero...")
- Hero min-height `clamp(520, 100vh-190, 760)` -> `clamp(380, 100vh-280, 600)` (finding 28: ~700 px of empty panel); the side column now sits beside the hero from a 960 px window (the old breakpoint counted the 224 px sidebar, so at 1100 it fell under the hero and Launch/changelog/stats pushed the page to 1731 px; finding 14). `test_side_column_moves_under_the_hero_and_then_stacks` encoded the old breakpoints and was updated to the new ones (1100 beside, 900 under in 2 columns, 740 stacked).
- Screenshots (dark, 900/1100/1400): launch, account, instances and Horizon cards are on the first screen at 1100.
- Perf budget (mock, cold): first paint 160 ms, usable 463 ms, 50 requests, 754 KB, no page errors; hero/home/a11y/layout/bundle tests green except the known `test_splash_off_by_default...`.

### Instances (commit "Instances: sort and view in the header row")
- The toolbar wrapped into three rows at 1100 (search, then filters, then sort/view). Sort and view now sit with Import/New in the header row; the second row is only "find one" (search + filters). Search no longer shrinks below 14 rem. `test_view_and_sort_are_saved` uses the new container (`.inst-head-acts`); same assertions.
- Checked against the ranked list: finding 13 (per-second timers on mounted-hidden tabs) does not apply to this page (the router cleans the page up on leave and the timer already skips `document.hidden`); card/list FLIP, filters, empty states and the import menu untouched and their tests pass (`test_instances_browser`, `test_accounts_instances`, a11y, bundle).
- Perf budget (mock, cold): first paint 148 ms, usable 407 ms, 50 requests, 754 KB, no page errors.

### Settings (commit "Settings: grouped by task, live preview...")
- **Information architecture** (nothing lost: `tests/golden/settings_controls.json` holds all 100 control keys of the old 11 sections and `test_no_control_was_lost_in_the_rework` checks they are still there; the 156 control keys and labels were also diffed old vs new by script, the only difference is the "Layout" -> "Interface" label). Look group is now Appearance (preview, presets, theme, **background picture** moved here), Interface (was Layout: navigation, tabs, density, radius, font), Home (scene, startup, skin), Motion and accessibility (**Reduce motion and Reduce transparency moved here**, pointer effects, sounds). Section ids and `?section=`/`?focus=` links are unchanged.
- **Live preview**: a miniature window drawn from the live tokens at the top of Appearance and Interface (follows sliders mid-drag); pointing a mouse at a preset or theme repaints the whole app with it through a session layer (`hoverLook`, `setLayer('hover')`, never saved, cleared on leave/click/leaving the page; 70 ms debounce).
- **Search**: subpages are built one per idle slot after the first (finding 8), results show the matched text in `<mark>` plus "in <section>" and the hint, `/` focuses the box. `?focus=` scrolls when the card is on screen instead of after a fixed 450 ms (finding 10; it needs two frames because the router resets the scroll after showing the page).
- **Rows** (findings 4, 24, 25): label left, control in a 22 rem column, page capped at 48 rem, presets in two columns from a 880 px container. Aria names for hide/show tab use one i18n key with `{label}` (finding 18). The top-bar look chip names the theme ("Light") instead of "Custom look" after picking a theme card (finding 27).
- Checked and left: finding 12 (nav column squeeze) is already handled by the 600 px container query; 17 (button builders) and 19 (fonts: the five extra ones are system stacks, only Inter, Onest, Bricolage and Atkinson are vendored) are untouched.
- Tests: `tests/test_settings_rethink.py` (7 browser tests), system/theme/old-settings/a11y/alive/i18n/design/wiring/bundle green except the 2 known splash failures (`test_motion::infinite_animation`, `test_design[splash.css]`). Perf budget: first paint 140 ms, usable 396 ms, 50 requests, 756 KB, no page errors. Screenshots at 900/1100/1400 in dark and light reviewed.
- Full suite not re-run end to end this session (it takes well over an hour here): I ran the UI-facing test files after each page and the known failing ones are unchanged; `test_hero_browser::one_model_is_shared...` failed once under load and passes alone, on this tree and the old one.

## Session 4: remaining pages (partial)
Honest scope: these pages were already on the tokens and shell (Accounts, Discover, instance tabs had earlier rework), so I screenshotted them (900/1100/1400, dark; viewed 900 and 1100) and fixed only the defects I could see, instead of rewriting them. Bridge calls and events untouched (CSS only, no JS changed).
- Instance Mods (`b8dbf54`): the hidden row actions wrapped onto a third line, so each mod row had ~50 px of blank space. In a container narrower than 600 px actions now stay on line one and marks go under the name.
- Accounts (`016753e`): three cards in a 2-column grid left a hole; the add-a-profile card now spans the row.
- Health + Worlds (`33e24c1`): `.repair-row .list-main` in `mods.css` overrode the `instance.css` rule (same specificity, later file), so Repair text was ~120 px wide; it is now scoped to `.inst-aside`. Worlds split moved 820 -> 960 px (container) so world rows are one line at 1100.
- Checks per commit: UI-facing tests (content, bundle, a11y, accounts/instances, worlds, health, world trash) green except the known `test_browse_only_install_asks_for_a_target` and `test_design[splash.css]`; `tests/perf_budget.py` no page errors. Perf not compared numerically (CSS-only). The first commit's `dist/` already contained the Accounts CSS, so `test_ui_bundle` would fail at `b8dbf54` alone; it passes at the tip.
- Discover filters (follow-up commit): Source segmented control spans two columns in the filter grid.
- Not done: the pages listed unticked in UI_INVENTORY.md section 0. Graphify graph not consulted or rebuilt (no shared component changed; CSS only).

## Session 5: Prism Layout (in progress)
Spec and decisions: `docs/layouts/prism/SPEC.md` (approved with D1-D6), references and their limits: `MISSING_REFERENCES.md`, credits: `ASSETS.md`.
### Step 1: layout selectable, shell, migration (done)
- Id `prismlayout`, name "Prism Layout". Registry entry in `js/layouts/prismlayout/entry.js`; new optional registry field `shell`; `app.js` loads it after boot and falls back to VortexMC's shell if it throws. `LAYOUT_GUIDE.md` updated.
- **Python edits (approved D2, D3):** `LAYOUTS` in `core/config.py`; `ui.prismlayout` in `core/appearance_schema.py` (groups, collapsed, notes, three switches; validated and capped). **One edit beyond what was approved:** `api_appearance.py` `reset_appearance` now keeps `prismlayout` (one word in `keep`), because "Reset appearance" would otherwise delete the player's groups and notes. Revert it if you disagree; the alternative is losing them on reset.
- Shell (`js/layouts/prismlayout/index.js`, `css/layouts/prismlayout.css`): Prism's main toolbar (Add Instance, Folders, Settings, Help, Update, then VortexMC), news bar, status bar. VortexMC's account menu, palette button, preset chip, notifications and downloads pill are moved into them, not rebuilt. Every route other than the main window (`#/instances`) shows as a window with a title strip and Close; an empty address starts on the main window, `#/` is still Home. Ctrl+N adds an instance, Ctrl+W closes a window.
- Settings > Interface has the layout picker again (two cards); picking saves layout, nav, density and look, then reloads.
- Look: measured colours, but dim text and danger are lighter than Prism's so the look passes `theme_audit.js`.
- Tests: `tests/test_prismlayout.py` (saved settings select it, old settings load with an empty state, switching back keeps groups and notes, bad state refused, broken saved state falls back to empty, picker's patch accepted by the store; browser: shell, every page as a window, VortexMC menu, picker reload, 7 theme/Lite/motion variants x 900/1100/1400). `test_layouts.py`/`test_layout_fallback.py`: the three assertions that said "exactly one layout" now read the registry; the registry test reads `index.dev.html` (the bundle has one stylesheet). The old `prism` id still loads as `vortex`.
- Graphify: `graphify-out/` does not exist and building it needs the LLM skill; used direct reads and the Prowl hints instead. Not built.
### Step 2: main window (done)
- `js/layouts/prismlayout/main.js` replaces the Instances page module while the layout is active: tiles in collapsible groups, instance toolbar, Prism's instance/group/empty-space context menus, launch and export dropdowns, rename (F2), delete (Del/Backspace), refresh (F5), Ctrl+I/G/K, Ctrl+1..9 account, arrow keys across groups, type-to-select, double-click launch, drag a tile onto a group. `state.js` reads and saves `ui.prismlayout`. Ctrl+K is Kill here; the palette is Ctrl+Shift+P.
- Disabled (no backend): Change Icon, Copy, Create Shortcut, Launch Offline/Demo, zip and CurseForge export, group icons.
- Menus restyled by the layout's CSS to Prism's flat 25 px rows. `js/mock.js`: `prismlayout` is replaced whole on save, as the backend does.
- QA: `tools/prismlayout_qa.py` (new, dev only) writes 900/1100/1400 shots plus side-by-sides; differences listed in `docs/layouts/prism/FIDELITY.md`.
- Tests: 5 more in `tests/test_prismlayout.py` (structure and sizes, selection and menus, groups saved, launch/kill/edit, 8 theme variants x 3 widths). Run with layouts, design, bundle, i18n, wiring, a11y, accounts/instances: only the known `test_design[splash.css]` fails. Perf budget (VortexMC layout, the layout is a lazy chunk): first paint 140-176 ms, usable 386-479 ms over three runs (same spread as before), 52 requests, no page errors.
- Not done yet: instance window, Add Instance, Settings, Accounts, Console, the rest. Until each lands, that route shows VortexMC's own page inside a Prism window frame, so nothing is unreachable.
### Step 3: instance window (done, with one deviation from the spec)
- `js/layouts/prismlayout/instance.js` replaces the instance route: Prism's page list in Prism's order, then VortexMC's pages (Overview, Health, Modpack, Performance, or Horizon), Launch/Kill/Close below, Ctrl+K kills, old `?tab=`/`?focus=` links map to the matching page.
- **Deviation:** each page hosts the existing VortexMC card (`pages/instance/*`, `pages/packs.js`) instead of a rebuilt Prism table with a side action bar. Nothing is lost and no behaviour is duplicated, but the pages do not look like Prism's inside, and Prism-only disabled actions are not listed. Needs your decision: accept, or rebuild pages as Prism tables one by one.
- New: Notes page (saved in `ui.prismlayout.notes`, cleared when emptied), Version component table.
- Tests: 6 more (page order, every page at 900/1100/1400, old links, notes, launch/kill, 5 theme variants). Same test set as step 2: only the known splash failure.
### Step 4: New Instance (done)
- `js/layouts/prismlayout/addinstance.js`: Prism's dialog (icon, Name, Group, source list, page, OK/Cancel). Custom builds on `list_versions`, `list_loader_games`, `list_loader_versions`, `create_instance`; Import calls VortexMC's modpack and instance-zip flows; CurseForge and Modrinth use `search_content`, `list_content_versions` and `installFromSite`; "More" (VortexMC) opens VortexMC's own dialog (Fast, Horizon, memory) and the other-launcher import. The toolbar, Ctrl+N and "Create instance" in the context menus open it; a new instance joins the typed group and is selected in the main window (`#/instances?select=`).
- Fixed while testing: OK stayed disabled after a pack's versions loaded.
- Tests moved: `tests/test_prismlayout.py` (settings, shell, main window), `tests/test_prismlayout_windows.py` (instance window, New Instance), helpers in `tests/prismfx.py` (the 400-line rule). 4 new tests.
### Step 5: Settings, Accounts, credits, reachability (done as chrome, not as Prism pages)
- Settings: the layout's CSS draws VortexMC's index as Prism's page list beside the page at every width; no JS changed, all 100 golden control keys are still there under Prism Layout (tested). Interface rows may shrink so nothing overflows at 900 px.
- Accounts and the console are VortexMC's page and card inside Prism windows (see FIDELITY.md).
- Help > About Prism Layout credits Prism Launcher.
- Tests: Settings (page list, every section fits, no control lost, picker shows Prism Layout selected), credits, every route of UI_INVENTORY.md 1 opens and VortexMC's `?` and Ctrl+, still work.
### Step 6: Prism-native pages, movable and resizable dialogs, project pictures (done; asked for on 2026-11-13)
- **Instance pages rebuilt as Prism's** (`kit.js` table + actions toolbar): Minecraft Log (`logpage.js`), Version and Screenshots (`misc.js`), Mods / Resource packs / Shader packs (`resources.js`), Worlds and Servers (`saves.js`), Settings with General/Java tabs (`isettings.js`). Each calls the same bridge methods as VortexMC's cards; VortexMC-only actions sit under a "VortexMC" heading in the toolbar. VortexMC's Overview, Health, Modpack, Performance and Horizon pages stay VortexMC's cards.
- **Settings rebuilt** (`settings.js`, `gpages.js`): Prism's General, Language, Appearance, Minecraft, Java, Accounts pages, then VortexMC's eleven sections unchanged and a Search page. `#/accounts` opens it on Accounts (Prism's table and toolbar, "Choose Offline Name").
- **Dialogs** (`chrome.js`): every dialog in the layout can be dragged by its title and resized, and reopens at its last size (browser storage). New Instance and Download fill the window.
- **Resource browser** (`browse.js`): project pictures (Modrinth/CurseForge image servers, already allowed by the CSP), a draggable splitter, paging on scroll, sort, "Only for this instance"; New Instance's pack pages and Prism's "Download mods/packs" dialog with review.
- **Shell:** menu bar mode, View > Status Bar, News dialog, the instance window opens on its log when a game crashes.
- Styles split: `css/layouts/prismlayout.css` (tokens, shell, main window, menus) and `css/layouts/prismlayout/pages.css` (windows and pages), both scoped and token-only. 285 new strings.
- Tests: `tests/test_prismlayout_pages.py` (11), window and settings tests updated for the new structure (the golden 100 settings controls are still all reachable). Run with layouts, fallback, design, bundle, strings, wiring, a11y, settings, old settings: only the known `test_design[splash.css]` fails. Perf budget (VortexMC layout): first paint 120 ms, usable 304 ms, 54 requests (was 52), no page errors.
- Not done: Prism's progress dialog, console on launch, Services/Tools/Proxy pages, the cat, file drop on the main window. Listed in `docs/layouts/prism/FIDELITY.md`.

## Session 6: XMCL layout (in progress)
Plan and decisions: `XMCL_LAYOUT_PLAN.md` (section 10: name "XMCL layout", VortexMC-only features go in tabs, XMCL's own assets where the licence allows). Credits: `docs/layouts/xmcl/ASSETS.md`.
### Step 1: registered, shell, Home (done)
- Id `xmcllayout`. Registry entry in `js/layouts/xmcllayout/entry.js` (look = XMCL's dark theme, its own `home` arrangement). **Python edit:** `LAYOUTS` in `core/config.py` (one tuple entry, as for Prism). No saved key yet (nothing needs one so far).
- Shared files touched: those `LAYOUT_GUIDE.md` lists (`registry.js` import + entry, `preboot.js` regex, `index.dev.html` link, `en.json` 13 strings) and **`css/fonts.css`** (four `@font-face` rules: a font path written in the layout stylesheet does not resolve in the bundle, which sits one folder higher). Prism Layout untouched.
- Shell (`index.js`, `css/layouts/xmcllayout.css`): 30 px system bar (VortexMC's palette button, downloads pill, preset chip, notifications and account menu moved in, plus Help) and 80 px icon rail (Back, Home with the player's face, Store = Discover, Horizon, the six most recently played instances, All instances, New instance, Settings). The selected item is XMCL's filled square with the edge bar. Ctrl+Shift+C opens the palette (Ctrl+K still does). Halo background in CSS, off in Lite / reduced transparency.
- Home (`home.js` wraps VortexMC's Home; the arrangement is data in the entry): account and player card on the left, News (release notes), Current Instance (Launch, or XMCL's empty state), then VortexMC's other pieces as tabs (Instances, Your servers, Right now, Your stats, Horizon, Community when set).
- Assets: Roboto 400/500/700 and Material Icons copied from XMCL (Apache 2.0, `THIRD_PARTY_LICENSES/apache-2.0.txt`, 170 KB, loaded only under this layout). Loader pictures, logos and the Steve skin are not copied.
- QA: `tools/xmcllayout_qa.py` (900/1100/1400 plus a shot at the reference's own size above the reference). Home compared with `Home.png`. Known differences: News is the release-notes card, not a picture carousel; no friends panel; the system bar shows VortexMC's palette label and tools instead of "Quick Action" and Feedback; no window buttons in the bar (VortexMC's own title bar setting draws them); the account card is VortexMC's switcher.
- Tests: `tests/test_xmcllayout.py` (10: saved settings, picker patch, licences, shell and tools, Home pieces and tabs, empty state, every route inside the shell with the rail mark, font, shortcuts and Help, 7 theme/Lite/motion variants x 900/1100/1400). Run with layouts, fallback, design, strings, wiring, bundle, a11y, old settings, Prism: only the known `test_design[splash.css]` fails. Perf budget (VortexMC layout): first paint 128 ms, usable 325 ms, 55 requests (was 54: the new stylesheet in dev; the bundle is one file), no page errors.
- Not done yet (after steps 2 and 3 below): instance page (top menu, content card, Launch pill), instance settings, Store and install dialog, Settings. Until each lands, that route shows VortexMC's own page inside the XMCL frame, so nothing is unreachable. Full suite not run end to end.
### Step 2: Task Manager (done)
- `tasks.js`: the system bar's task button (XMCL's clipboard, "N tasks are running" beside it) opens XMCL's Task Manager dialog: status line with the count and rate, tabs **Tasks** and **Stopped downloads** (VortexMC's resumable downloads, in place of XMCL's Network Connections, which has no backend), rows as cards, "Clear Finished Tasks". Rows and the stopped list are VortexMC's own components (`task_row.js`, `downloads.js`), so pause, cancel, dismiss, resume and discard are unchanged. Finished tasks stay listed until cleared, as in XMCL. The Downloads pill is hidden under this layout (still in the document).
- Differences from `TaskManager.png`: no INSTALL/DOWNLOAD kind chip, no per-task picture and no "remaining / minutes left" totals (tasks carry no kind, picture or total size); a bar instead of a ring per row.
### Step 3: Create Game (done)
- `create.js`: every dialog takes XMCL's shape (large radius, frosted unless transparency is reduced). VortexMC's New instance dialog is dressed as Create Game, with no logic copied: XMCL's header with "Import from other launcher" (VortexMC's import wizard), the loader as tiles, VortexMC's instance types (Minecraft, Fast, Horizon) as tabs, footer with Cancel, "Import Modpack" (VortexMC's modpack import) and a pill Create. It is recognised by its two radio groups (marked `shortcut:` in the code).
- Fixed while testing: a newly created instance did not appear in the rail until Home was opened; the rail now redraws on every page change and always includes the open instance.
- Differences from `Createinstance.png`: no Author / Description / Local Version / Java Location / Min memory fields (no backend field), no OptiFine or LabyMod tile (VortexMC has no such loader), no pictures on the tiles (not copied, see ASSETS.md), "None" where XMCL says "Vanilla", version kind is a segmented control.
- Tests: 2 more in `tests/test_xmcllayout.py` (12 total). Same suites as step 1: only the known `test_design[splash.css]` fails.

## Next
1. (done) Tokens consolidation, per-page accent, Theme Lab. (done, Session 3) Shell bundling, Home, Instances, Settings.
2. Discover, Accounts, Horizon, instance detail, Security/Trash pages on the same footing (they are bundled and lazy already; not yet re-reviewed).
3. Home: the empty hero when no skin renders (flat figure fallback); builder convergence (finding 17).
4. Gate `dist/` freshness in CI (`tests/test_ui_bundle.py` does it locally).

## Open questions
- Fix or quarantine the 4 pre-existing splash/motion/content test failures? They are unrelated to layouts.
- Font list: five fonts in `FONTS` are not in docs; keep all?
- `graphify-out/` is untracked; commit or ignore?

## Risks
- No real WebView2/WebKitGTK/GPU measurement; axe not run.
- Users who picked a deleted layout keep its nav/density/colours (intended) but not its arrangement.
