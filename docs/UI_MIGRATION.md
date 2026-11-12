# UI migration log

One section per phase. The old names kept working until P9; P9 renamed every use and deleted the shim (section P9).

## Token map (old -> new; the old names are gone since P9)
Since P1 the new names owned the values and the old names were aliases in compat.css. P9 renamed all 112 uses and deleted the file.
| Old (alias) | New (owner) | Note |
|---|---|---|
| `--surface` | `--surface-1` | also on `.scene` |
| `--surface-2` | `--surface-2` | same name, no alias |
| `--surface-hover` | `--surface-3` | also on `.scene` |
| `--text` | `--text-1` | also on `.scene` |
| `--text-dim` | `--text-2` | also on `.scene` |
| none | `--text-3` | new third level, real values since P1 |
| none | `--surface-solid` | real token, the glass fallback |
| `--focus-ring` | `--focus` | |
| `--accent-contrast` | `--on-accent` | |
| `--danger` etc. and `-soft` | `--status-{danger,success,warning,info}` and `-soft` | `ui.colors` keys keep the old names on disk, `COLOR_KEY` in color_core.js maps them |
| `--glass-fill` | `--glass-bg` | |
| `--glass-edge` | `--glass-border` | |
| `--glass-hi` | `--glass-highlight` | |
| none | `--glass-blur`, `--glass-sat` | already the brief's names |

Unchanged names: `--bg`, `--border`, `--accent*`, `--dur-1..4`, `--ease-standard|out|in|spring`, type, spacing, radius, shadows.

Class map: P2 renames no class; every old class still draws (rebuilt in place). Builders in `ui.js` and `controls.js` are the wrappers: pages keep calling them and get the new components.
| Old | New | Note |
|---|---|---|
| native `<select class="select">` | `.select-native` (invisible, still the value) + `.select.select-face` button | done by `select()` and `selectBox()`; `wrapper.firstChild` is still the `<select>`, `data-key` stays on it, the face has `<key>-face` |
| `.listbox-pop`, `.listbox-option`, `.listbox-group` | `.menu`, `.menu-item[role=option]`, `.menu-group` | `listbox()` API unchanged; styles moved from channels.css to menus.css |
| `.popover .menu-item` hover layer | `.menu` + `.menu-glide` | old popovers keep the layer until P4 moves them to `menu.js` |
| CSS-only `.tip:hover > .tip-text` | `.tip-text.is-shown` set by `tooltip()` | hand-written tips must use `tooltip()` (none left) |

## Traps
- A custom property resolves where it is declared: an alias on `:root` shows `:root` values inside a scope that redefines the target (`.scene`). That is why P9 renamed instead of aliasing again; never reintroduce an alias.
- `--ease-emphasized-out` is a real token since P3 (motion.css), never an alias. Defining it switched on the hero reveal, the launch zoom and the splash exit; check them on real webviews.
- New alive or look values reach first paint only through `BOOT_LOOK` + preboot (`degrade` does). The ambient canvas reads colors through a probe (`alive/color.js`), so a token must resolve to a color the probe can compute.
- `.accent-scope` re-derives the ramp from `--accent`: one rule, `:root, .accent-scope`.
- An element that scopes `--accent` sets `--on-accent` itself (scene.js does; color_core.js for the root).
- The colors in `css/themes/*` also live in `NEUTRALS` in color_core.js, because the CSS is not loaded at preboot. A test keeps them equal.
- `preboot.js` writes look values inline on `<html>`, and `theme.js` applies config after boot, which overrides URL parameters in mock mode. New look values need DEFAULTS, SCHEMA, `BOOT_LOOK` in main.py, preboot and mock.

## P0
Added: `css/compat.css`, `tools/ui_inventory.py`, `tools/ui_snapshot.py`, `tests/test_ui_compat.py`, `docs/UI_INVENTORY.md`, `docs/UI_INVENTORY_DATA.md`, `docs/UI_MIGRATION.md`.
Changed: `ui/index.html` (one `<link>`), `docs/DESIGN.md`, `docs/STATE.md`.
Deleted or renamed: none. Existing tests changed: none. Settings schema: unchanged.

Proof of no visual change: `python tools/ui_snapshot.py shoot <old ui> before --height 2600`, the same on the new tree, then `diff before after`.

## P1
Settings schema 1 to 2 (`core/config_migrate.py`, runs once at load, old file stays as `config.json.bak`). Migration: accent and font missing from the file get the old defaults; stored colors become saved theme `my-theme`, "My theme"; `preset_id` empty.
New keys in `ui`: `theme_id preset_id themes presets instance_presets tint_hue tint_strength tint_auto warmth surface_style glass_blur glass_opacity glass_sat border_strength shadow_strength ui_scale backdrop`. New font values `onest`, `atkinson`. New color key `text-3`. Defaults changed for new installs: accent, font.
Bridge: two methods added, `export_preset`, `import_preset`. `export_theme` and `import_theme` keep their signatures; the export is now `<slug>.vortextheme.json` version 2, and `import_theme` also adds a saved theme. `reset_appearance` keeps saved themes, presets and bindings. Backgrounds a saved preset points at survive a change of background.
Added: `core/{appearance_schema,config_migrate,config_rules}.py`, `css/appearance.css`, `js/{color_core,theme_audit,preset_engine,auto_tint,glass_sheen,mock_appearance}.js`, `js/components/{presetchip,theme_editor,theme_editor_fields,name_dialog}.js`, `js/pages/settings/presets.js`, `assets/grain.png`, six font files, three license files, `tests/test_theme_{system,browser}.py`.
Deleted or renamed: none. Strings removed: `presets.mist`, `presets.paper`, `presets.tide`, `settings_theme.my_name`.

Existing tests changed (each is a value the brief or the approved direction changed, intent kept):
- `test_appearance.py`: export file names are `.vortextheme.json`; the too-large case is 300,000 characters (cap 256 KB); light window color; preset shape is `values`; `activeThemeId` test uses a saved theme instead of an old preset.
- `test_design.py`: tokens read through the new names; accent-text mix for light is 75% and uses the painted fill; status tint 10%; adds `text-3`; the ramp check reads the whole file because the ramp has its own rule.
- `test_glass.py`: tokens read through the new names and from tokens.css as well as the theme file.
- `test_paths_config.py`: the saved version is 2.
- `test_ui_browser.py`: the default font test checks Onest (renamed `test_interface_font_loads_and_icons_resolve`).
- `test_ui_compat.py`: untouched, it passes with the direction reversed.

## P2
Components rebuilt in place with every state; the gallery has seven tabs (`#/design?tab=foundations|controls|menus|overlays|feedback|data|motion`).
Added: `css/menus.css`, `css/pickers.css`; `js/components/{float,menu,menu_items,select,glide,inputs,tooltip,avatar,stat,colorpicker,dropzone}.js`; `js/pages/design/{kit,fields,choices,menus,overlays,data}.js`; icons `minus ellipsis arrow-up trending-up trending-down clock wifi-off` (appended to the sprite, the rest untouched).
Rewritten: `css/{buttons,forms,surfaces,feedback,data}.css`, `js/components/{ui,controls,dialog,toast,listbox}.js`, `js/pages/design.js`, `js/pages/design/{controls,feedback}.js`. Changed: `css/{motion,tokens,channels,settings,design}.css`, `index.html` (two links), `pages/settings/theme.js` and `components/theme_editor.js` (accent picker is now `colorField`), `pages/design/foundations.js` (block moved to `kit.js`).
Deleted or renamed: none. `.color-input` rules removed from settings.css (no user left). Strings: 310 added (`gx.*`, `menu.*`, `color.*`, `dropzone.*`, `avatar.*`, `ui.*`), 102 removed (`design_controls.*`, `design_feedback.*`, `design.feedback_and_data`: the old gallery text). Settings schema: unchanged. Bridge: unchanged. Existing tests changed: none.
API additions (old calls behave as before): `button` variant `danger-quiet`; `toggleButton`, `splitButton`, `setButtonState(btn, 'busy'|{progress}|'success'|'error'|'idle')`, `progressRing`, `badge(..., {live, count})`, `chip({onRemove})`, `banner({kind:'offline', onDismiss})`; `formField({ok})`, `checkbox({hint, indeterminate})`, `slider({format})` with a value bubble, `segmented` options take an icon, `tabs` items take a count and `onChange(id, dir)` gets a direction, `swapPanel(panel, dir)`, `select({placeholder, disabled})`, `textInput`, `numberStepper`; `openDialog({shape: 'modal'|'wide'|'drawer'|'sheet', from})` (no actions = no footer row); `toast.warning`; `menu.js`: `openMenu`, `menuButton`, `contextMenu`, `openPopover`; `colorPicker`, `colorField`, `dropzone`, `avatar`, `statTile`, `odometer`, `setOdometer`.
Behavior notes: `tabs()` calls onChange only when the tab really changes. A dialog gives focus back to its opener. Tooltips wait `--tip-delay`, show one at a time and are `position: fixed`, so they never widen a page (the old M10 overflow note is gone with it).
Left for later phases: old popovers (account menu, preset chip, bell, task tray, play picker) still use `popover.js` and only animate in (P4, P5); two native number inputs (instance settings, Horizon server) wait for `numberStepper` (P6, P8); file pickers on the skin, background and theme pages wait for `dropzone` (P5, P8); sheen sweep and magnetic pull on primary buttons are motion (P3).

## P3
Motion engine and alive layer (see DESIGN.md > Motion engine and alive layer). Settings schema 2 to 3 (`config_migrate._v2_to_v3`): someone with `hero_particles` off starts with `ambient_particles` off; everything else takes defaults.
New keys in `ui`: `ambient` (true), `ambient_particles` (`off|embers|dust|snow`, default `embers`), `ambient_spotlight` (true) are preset values (PRESET_RULES, PRESET_KEYS, LOOK_DEFAULTS; built-ins: Ember embers, Glass Dawn, Deep Current and Moss dust, Monochrome off without spotlight, Dusk snow); `auto_degrade` (true), `degrade` (0-3, saved by auto-degrade). `degrade` travels in the boot URL when not 0 (`BOOT_LOOK`), preboot writes `html[data-degrade]`.
Added: `css/alive.css`; `js/sound.js`; `js/motion/{spring,animate,pointer}.js`; `js/alive/{flags,budget,fps,color,scene,power,ambient,index}.js`; `js/pages/settings/motion.js`; `js/pages/design/{alive,alive_more}.js`; `tests/test_alive.py`, `tests/test_alive_browser.py`.
Changed: `css/{motion,tokens,design,compat}.css`, `css/themes/{light,amoled,high-contrast,glass-dark,glass-light}.css` (ambient strength, light-theme ambient colors, glare), `index.html` (one link), `js/{motion,app,preboot,presets,mock,mock_appearance}.js`, `js/motion/{math,tokens}.js` (linear() easing is read), `js/hero/{sound,prefs,particles}.js` (sound re-export, degrade gates particles and parallax, hero claims the budget), `js/components/toast.js` (fires `vx:toast`), `js/pages/{settings,design}.js`, `js/pages/settings/hero.js` (sounds moved to Motion and effects), `js/i18n/en.json`, `core/{config,config_migrate,appearance_schema}.py`, `main.py`.
Deleted or renamed: none. Strings: 78 added (`alive.*`, `gx_alive.*`, `gx.tab_alive`), 1 removed (`settings_hero.tiny_sounds_for_launching_and_errors`), 1 changed (`settings_hero.ambient_particles` is now "Particles in the scene", so it does not read like the new app-wide switch). Bridge: unchanged.
Existing tests changed (the saved settings version is now 3, intent kept): `test_paths_config.py` line 48, `test_theme_system.py` line 74. Flaky before and after P3 in this sandbox (about half the runs, same rate on the P2 tree): `test_motion_browser.py::test_pages_enter_with_direction_and_fast_loads_show_no_skeleton` (the instance page sometimes takes over 120 ms) and `test_theme_browser.py::test_settings_follow_a_switch_made_elsewhere` (presses Alt+3 150 ms after the chip, before Settings has rendered).
Behavior notes: Lite now also means solid surfaces (no backdrop blur). The alive layer starts after the first page renders. Idle main-thread cost, headless Chromium with software rendering, Instances page, 4 s after 7 s idle: before P3 0.0%; ambient light only 0.6%; with embers 2.1%; Lite 0.0%. `.app` has `z-index: 2` (was 1) so the canvas can sit between it and the background picture. Primary buttons get a `.btn-sheen` child on first hover. Gallery tab `#/design?tab=alive`. Mock: `&ambient=0 &ambp=snow &spot=0 &degrade=2 &autodegrade=0 &saver=1`.

## P4
App shell. Settings schema 3 to 4 (`config_migrate._v3_to_v4`, no value rewritten). New keys in `ui`: `nav_compact` (false), `title_bar` (false), `palette_recent` (ids, max 6, shape checked). `nav_compact` travels in the boot URL as `rail=compact`, `title_bar` as `titlebar=1`, only when on; preboot writes `html[data-rail]` and `html[data-titlebar]`; app.js writes `html[data-os]`. Mock: `&rail=compact &titlebar=1 &nav=top`.
Bridge, added only, nothing changed: `window_action(action)` (minimize, maximize toggle, close) and `window_resize(width, height)`. Behind `ui.title_bar`, default off. With it off the window opens exactly as before (`frame_args` returns nothing). Needed because a drawn title bar has no other way to reach the window. Rule 1 note: this is the one backend addition in P4.
Added: `css/shell.css` (shell rules moved out of base.css, then rebuilt); `assets/mark.svg` (our logo mark, three tapered arms, generated, no license needed); `js/components/{topbar,rail,titlebar}.js`; `js/motion/page.js`; `js/pages/design/shell.js`; `tests/test_shell.py`, `tests/test_shell_browser.py`.
Rewritten: `js/components/{sidebar,palette,presetchip,accountmenu}.js`. Changed: `index.html` (one link, `.rail-inner`, `.rail-foot`, `#titlebar`, `.topbar-lead`, `.topbar-tools`, `#page-crumb`), `css/{base,tokens,motion,splash,surfaces,palette,accounts,appearance,notify,design}.css`, `js/{app,router,routes,preboot,mock,motion}.js`, `js/components/{glide,menu,menu_items,dialog,toast,notify,tasks,shortcuts,ui,palette_items}.js`, `js/pages/design.js`, `js/pages/settings/layout.js`, `core/config.py`, `core/config_migrate.py`, `main.py`, `api_app.py`, `services/window_ctl.py`.
Deleted or renamed: none. `popover.js` stays for one user, the play picker (`pages/home/launch.js`, P5).
Class map: `.nav-item > span` is `.nav-label`; the current page's fill moved to `.nav-glide`; `.account-menu-name`, `.preset-menu-name` removed (the menu engine draws the row); `.account-menu`, `.preset-menu` now sit on `.menu`; `.notify-pop`, `.task-pop` are panels inside a floating `.popover` under `body`, no longer inside `#notify` and `#task-pill`. `.page-ghost` is new (a page on its way out); `.view[data-axis]` says the direction. Route `settings` uses the `settings` gear instead of `sliders-horizontal`; routes take `mi` (`settle`, `turn`, default `pop`).
API additions: `glide(host, 'pill', current)` returns `{el, move, place}`; `openMenu({className})`, items take `key` (`data-key`); `openPopover({focusPanel})`; `panelButton(button, panel, {label, onOpen})`; `originFrom` exported from dialog.js; `retire(outlet)` in motion.js; `setRailCompact(bool)`; `button({variant:'primary'})` carries its sheen band.
Behavior notes: dialogs now start on the main action, or on Cancel when the main action is dangerous, not on the x. The same toast again counts up (x2, x3). The oldest toast leaves properly and takes its Undo with it (it used to vanish and leave Ctrl+Z pointing at it). Toasts sit in the top layer via `popover="manual"`, so they show above dialogs; a modal keeps the page inert, so Undo on a toast behind a modal is Ctrl+Z only. `#page-title` holds a `span` (it cross-fades); `textContent` is unchanged.
Strings: 32 added (`shell.*`, `gx.shell_*`, `gx.tab_shell`, `palette.recent|move|run`, `toast.repeated`, `settings_layout.compact_sidebar*`, `settings_layout.title_bar*`), 0 removed. The palette footer's hardcoded "move" and "run" now go through `t()`.
Existing tests changed, intent kept: saved version 3 to 4 in `test_paths_config.py` line 48, `test_theme_system.py` line 74, `test_alive.py` line 103. Popovers now leave with an exit and live under `body`: `test_theme_browser.py` (focus is on the list, the row is `aria-activedescendant`; waits for detach), `test_a11y_browser.py` (waits for detach), `test_home_browser.py` (`.notify-pop`; the old `.empty` check only ever matched the hidden bell and task panels, now it waits for Home's own empty state or hero).

## Manual check (P4)
1. `git tag pre-ui4`, apply the zip, delete nothing.
2. `pytest`: only the failures listed in the delivery note.
3. Click down the rail, then up: the pill glides, the amber slit moves with it, pages travel up or down with the direction. Settings > Layout > Top tabs: same, sideways.
4. Press the arrow at the bottom of the rail: the icons stay still while the rail slides. Hover an icon: a tooltip. Resize below 1000 px: icons only, arrow gone.
5. Open an instance: "Instances > Instance" in the bar, the crumb goes back. Scroll a long page: a line appears under the bar.
6. Ctrl+K: grows from the search field if it had focus. Run something, reopen: "Recent" first. Bell, tasks, preset chip, account: open and close with a real exit, Esc returns focus.
7. Gallery > Shell: same toast twice shows x2; toast over a dialog stays on top.
8. Settings > Layout > Drawn title bar, restart. On Windows and WebKitGTK: drag by the bar, double click maximizes, the three buttons work, close-to-tray still applies, the right and bottom edges resize. Snap (Win+Arrow, dragging to a screen edge) is the OS's and may not work without a frame. Turn it off and restart if anything is wrong.

## P5: Home
Touched: Home, hero, panorama, skin, splash, notifications, Settings > Background, Panorama, Skin on Home. Additive bridge methods only: `add_panorama remove_panorama list_game_panoramas read_game_panorama set_custom_skin clear_custom_skin get_home_stats get_cursor_support get_cursor_position`. Nothing renamed. Schema 5: new `ui` keys start at their defaults, `backdrop` gains `panorama` and `game`, `pano_*`, `skin_source skin_file skin_variant cape_file flat_file` join preset values, `panoramas track_outside community_url` do not.
Deleted: `ui/js/components/popover.js`, `ui/js/pages/home/actions.js`. Renamed: none.
New: `api_home_media.py`, `services/{home_media,cursor_pos}.py`, `ui/css/panorama.css`, `ui/js/hero/{look,gestures,outside_cursor,picture_io}.js`, `ui/js/hero/panorama/{index,voxel}.js`, `ui/js/pages/home/side.js`, `ui/js/pages/settings/{panorama,skin_source}.js`, `ui/js/pages/design/home.js`, `ui/js/mock_panorama.js`, `tests/test_home_media.py`, `tests/test_home_browser_p5.py`.
Existing tests changed, intent kept: saved version 4 to 5 in `test_paths_config.py` line 48, `test_theme_system.py` line 74, `test_alive.py` line 103, `test_shell.py` line 48; `test_theme_system.py::test_js_and_python_agree_on_the_keys` skips the new file and source keys, like `bg_image`, because built-in presets do not set them.
Behaviour changes: an empty Home keeps the hero and offers the first instance. Hero particles at dusk and night over the painted scene are fireflies. Parallax now listens on the window. `.scene-info`, `.scene-far`, `.scene-near`, `.action-*`, `data-tint` are gone.

## P6: Instances
Touched: Instances page, instance page and every tab, New instance dialog. Bridge: unchanged. Routes unchanged; `#/instance` keeps `tab=` and `focus=`. New tab ids: `overview mods worlds screenshots console health settings`; `focus=console` and `focus=issues` land on their tabs; old links without a tab open Overview.
Schema 6 (`config_migrate._v5_to_v6`, nothing rewritten). New `ui` keys: `instances_view` (`grid|list`), `instances_sort` (`recent|name|played`). No boot query: nothing before first paint reads them.
Added: `css/{instances,instance}.css`; `js/components/{skyline,instance_status}.js`; `js/pages/instances/{card,query}.js`; `js/pages/instance/{header,overview,content,views}.js`; `js/pages/design/instances.js`; `tests/test_instances_browser.py`; icons `layout-grid list activity` (appended to the sprite); mock `&seed=many`.
Rewritten: `js/pages/{instance,instances}.js`, `js/pages/instance/{settings,loader}.js`. Changed: `js/pages/instance/{mods,mods_row,issues,console,worlds,backups,servers,performance,modpack,repair,screenshots,fastmods}.js`, `js/pages/instances/{new,fast}.js`, `js/pages/home/{side,status_panel}.js`, `js/components/{controls,inputs,states}.js`, `js/pages/design.js`, `js/{mock,mock_hero}.js`, `css/{game,channels,hero,mods}.css`, `index.html` (two links), `core/config.py`, `core/config_migrate.py`, `js/i18n/en.json`, `tools/icons.txt`, `assets/icons.svg`.
Deleted: `ui/js/hero/mood.js`. Renamed: none. CSS removed: `.mood`, `.instance-sub` (moved), old `.instance-*` block in game.css.
Class map: `.card-hero` on the instance page is `.inst-plate`; `.instance-marks` and `.status-mark` are no longer drawn (dead rules stay in channels.css until P9); `.shots-card` exists only on the Screenshots tab; the loader controls live in a drawer behind `[data-key='loader-change']`; `screenshotsCard` is gone, `screenshotsTab` serves both kinds.
API additions (old calls behave as before): `tabs()` result has `setCount(id, count, {alert})`; `numberStepper({blank, placeholder, snap})`; `inlineError(err, retry)`, `skeletonRows(n)` in states.js; `issuesCard({onReport})` and `.redraw()`; `launchTask` exported from status_panel.js; `chipState` kinds are now real badge kinds (`ok bad warn`; `success danger warning` drew gray on Home since P5).
Existing tests changed, intent kept: saved version 5 to 6 in `test_paths_config.py:48`, `test_theme_system.py:74`, `test_alive.py:103`, `test_shell.py:48`, `test_home_media.py:150`. Import buttons moved into the Import menu: `test_import_browser.py`, `test_security_browser.py` (its dialog button is now looked up inside the dialog, the page has an Import too). Cards moved to tabs: `test_media_browser.py` (opens the tab; `.card-hero` is `.inst-plate`; a Horizon instance now has a Screenshots tab, so `.shots-card` left that assertion and the check is no Worlds tab), `test_security_browser.py`, `test_theme_browser.py`, `perf_budget.py`.
Strings: added `instances.*` filters and sort, `instance_overview.*`, `instance_content.*`, `gx_inst.*`, `states.you_are_offline`, `states.that_did_not_load`. Hardcoded English moved into `t()`: the loader note, fast mods intro, "played", "files". Changed: empty-state bodies no longer repeat their new titles.
Behaviour changes: per-instance accent is gone, Play is one accent everywhere. Memory is exact in Settings and by slider in Performance, both as before. Tabs are built when first opened and stay hidden in the page, so a task running in one keeps its state.

## P8: Settings, Accounts, Horizon, security, import, servers, backups, trash
Bridge, routes, on-disk formats and backend: no change. Schema stays 6. Flags untouched.
- New: `pages/accounts/{rows,microsoft,dev}.js`, `pages/horizon/gate.js`, `pages/settings/{sections,about}.js`, `components/{login_views,server_signal}.js`, `pages/design/{accounts,system}.js` (gallery tabs Accounts, System), `tests/test_system_browser.py`.
- Rebuilt: `pages/{settings,accounts,horizon,security,trash}.js`, `components/login.js`, `pages/horizon/server.js`, `pages/security/{audit,data}.js`, `pages/skin.js`, `pages/instance/backups.js`, `css/settings.css`. Changed: `pages/instances/importwizard.js`, `pages/instance/servers.js`, `pages/home/servers.js`, `components/horizon.js`, `mock.js`, `mock_login.js`, `css/{accounts,horizon_native,security,import,motion}.css`, `js/i18n/en.json`.
- Deleted: none. Renamed: none.
- Settings is now `#/settings?section=appearance|layout|home|motion|launcher|java|downloads|storage|security|updates|about`. `?focus=updates|trash|setup|presets` still works and lands on the subpage holding that card. A plain `#/settings` opens Appearance.
- Mock: `window.__vxMockDev` + panel "Sign-in states (mock only)" at the bottom of Accounts; `&login=hold` stays on the code. The mock sign-in has its own task, so it passes through code, signing, done.
- Login signing state: the dialog moves on when the login task's progress goes above 0 (backend 0.4 and 0.8), with no new event.
- Class map: `.account-row` only lists players not in use; `.card-hero` left Horizon (`.hz-plate`); `.kv-wide` left the Horizon limits (`.hz-limits`); `.import-row` holds a skyline.
- Existing tests changed, intent kept: routes only, for controls that moved to a subpage: `test_hero_browser.py::test_settings_toggles_persist_and_lite_disables_the_rest`, `test_alive_browser.py::test_settings_section_and_gallery_tab`, `test_home_browser_p5.py` (custom skin, flat image, panorama library: `?section=home`), `test_alive_browser.py` (slow main thread), `test_palette.py` (update, launcher, overflow tests open their subpage; the shortcut test clicks Launcher first), `test_design.py` (gallery link moved to `settings/about.js`).
- Strings gone: `accounts.no_offline_profiles`, `login.open_and_sign_in_as`, `login.open_verification_uri_and_enter_this`, `security.what_vortexmc_checks_for_you_what`. Hardcoded English moved to `t()`: skin errors and hints, stored and hidden counts, `unknown`.

## Manual check (P8)
1. `git tag pre-ui8`, apply the zip, `pytest`: only the failures in the delivery note.
2. Settings at 900, 1100, 1400: index on the left, a scrolling strip when the page is narrow. Search "parallel", press the hit: it lands on Downloads and the row flashes.
3. `?mock=1&seed=1#/accounts`, bottom panel: Microsoft sign-in Off, On, Not configured; Accounts None, Offline only, Owns the game, No licence, Expired. Next sign-in: each failure, then press Sign in with Microsoft. `&login=hold` keeps the code and countdown up.
4. With Accounts set, open Horizon: the gate text changes per state and Install stays off.
5. Real app: code ring and clock, Copy code, signing line follows Xbox then profile, success, Sign out, Sign in again.
6. Horizon > Dedicated server: port stepper, EULA, Start, console, Stop.
7. Security: verdict, audit search and filter, Export diagnostics. Trash: chips, search, Leaving soon, a restore conflict.
8. Instances > Import: track moves through four steps, Back keeps it right. Worlds tab: backups grouped by day. Servers: Check status shows bars.
9. Skin page: Classic/Slim, cape tiles on a Microsoft account, drop a PNG.
10. WebKitGTK: `:has()` drives the settings row layout and the Accounts split; without it rows stay two columns.

## P7: Discover, content, packs, downloads
Bridge, routes, on-disk formats and backend: no change. Schema stays 6.
- New: `css/downloads.css`, `components/{glyph,task_row}.js`, `pages/discover/{target,results}.js`, `pages/design/content.js` (gallery tab Content), `tests/test_content_browser.py`.
- Rebuilt: `pages/discover.js` + `discover/{filters,install,versions,horizon}.js`, `horizon_project.js`, `components/{contentcard,tasks,downloads}.js`, `pages/packs.js` + `packs/{resource,row,shader}.js`, `css/{discover,packs}.css`.
- Touched: `pages/modpacks/flow.js` (`onTask`), `instance/{mods,mods_row}.js`, `skyline.js` (exports `hash`, `randomFrom`), `mock_content.js` (real summaries, pages of 8), `css/{mods,horizon_native,surfaces,feel,design}.css`, `index.html`.
- Gone: `.filter-row`, `.discover-bar`, `filterBar()`; strings `discover.install_as_new`, `discover.working`, `discover.pick_an_instance_above`, `discover.mods_shaders_resource_packs_and_data`, `discover.results_from_modrinth_and_curseforge`, `discover_filters.incompatible`, `discover_filters.set_by_the_chosen_instance_textcontent`, `discover_install.adding_title`, `discover_versions.not_for_this_instance`, `tasks.pause`, `tasks.tasks`.
- `contentCard(hit, { actions, foot, prefetch, onOpen })`: `foot` is new, `actions` now means only the top right.
- Test change, one assertion: `test_packs_browser.py::test_lists_in_priority_order_with_every_mark` read "Hash verified" as text; it is a quiet mark now, so it checks the `.mod-verified` label.
- Hardcoded strings moved to `t()`: card author and downloads, "installed" toast, source notices, task states, `a new instance`. The `label !== 'Install'` check that broke under translation is gone.

## Manual check (P7)
1. `git tag pre-ui7`, apply the zip, `pytest`: only the failures in the delivery note.
2. Discover at 900, 1100, 1400: filters beside results at 1400, under Filters below. Change target from the skyline button; a modpack tab says it makes its own instance.
3. Install a mod: the button fills, then Installed, nothing else moves. Press ... > Versions, or the title: a drawer with Releases and Beta chips.
4. Turn on Show incompatible: a chip appears, its x clears it. Disconnect the network: offline state with Try again.
5. Start any install, open the pill: ring and percent, row with step on the left and speed on the right, Pause, Cancel. `?mock=1&downloads=stopped`: Resume all, Retry, Discard.
6. Packs: two columns at 1400, drag, arrows, Alt+Up. Shader tab: pick a pack, it moves to the top strip.
7. Real data only: CurseForge icons and long category lists, thumbnails, and WebKitGTK `:has()` on the shader page (without it, one column).

## Manual check (P6)
1. `git tag pre-ui6`, apply the zip, delete `ui/js/hero/mood.js`.
2. `pytest`: only the failures in the delivery note.
3. Instances at 900, 1100, 1400 px, `?mock=1&seed=many`: search, chips, sort and the grid/list switch move the same cards. Restart: view and sort are kept.
4. Press Play on a card: chip, step text and bottom bar run, then green ring, running clock, amber light on the skyline; Stop returns it. `&slow=1` for a slower run.
5. Open a card (real webview too): the skyline travels to the plate. WebKitGTK may have no View Transitions; then the page slides in as usual.
6. Tabs: arrows, Home, End; Back leaves the page rather than walking tabs. Scroll a long mod list: the tab bar sticks. Switching keeps the bar in place.
7. Vanilla instance > Content: Choose a loader, drawer, Apply; the mod list appears. Settings: rename shows on the plate and top bar; width empty means default; a risky JVM argument asks first.
8. Health: fix one issue, the tab count and the chip follow. Console: filter, Follow, Export, with a game running. Screenshots folder polling only while the tab has been opened.
9. Light, Glass Dark, AMOLED, High contrast: plate and cards hold together; ridges melt into the card on solid surfaces.

## Manual check (P5)
1. `git tag pre-ui5`, apply the zip, delete the two files above.
2. `pytest`: only the failures in the delivery note.
3. Home at 900, 1100, 1400 px: figure and Launch on one center line, name tag above the head, feet around the lower third. 1100: right column under the hero. 900: one column.
4. Move the cursor to every window corner, over the rail too: head up to about 70 degrees, the body follows late, no wobble. Leave the window or switch away: eases to straight ahead.
5. Click the figure: wave. Drag: turns and coasts. Double click: pose. Space or Enter with it focused: wave.
6. Settings > Skin on Home: Custom PNG, drop a 64x64 skin (preview first, Apply), toggle Slim, add a cape and drag the figure on Home to see it, Reset. A 50x50 file is refused by name. Flat image: any PNG leans to the cursor. Save a preset with it.
7. Settings > Panorama: add one picture, a 2:1 picture, six square faces; each rotates or holds as it should; remove; change sliders. Source > Installed game's title panorama: pick a version; check the faces join correctly and rotate. If the path `assets/minecraft/textures/gui/title/background/panorama_N.png` is not in your jar, it falls back to the painted scene.
8. Launch: split opens with instances, Launch profile (Safe mode), worlds and servers. Press Launch: the split becomes the step text and bar, the hero dims, then Stop plus the Running panel with playtime and Show console. `?mock=1&seed=1&fail=1`: reason and Repair. Minimize on launch on: the window hides.
9. Presets from the chip while on Home: the sky changes in place, Alt+1..6.
10. Restart: splash with real steps; `--no-splash` and Reduced motion skip it. Settings > Setup runs the first-run wizard, close it mid-way, it resumes. Bell: unread badge pops, New and Earlier.
11. Windows and X11 with python-xlib: Skin on Home shows Track cursor outside window; turn it on, the head follows outside the window. On a scaled display check the head points the right way. WebView2 and WebKitGTK: rotation smooth, CPU low, figure not black after page switches.

## Manual check (P3)
1. Home, Instances, Settings at 900, 1100, 1400 px in Dark, Light, Glass Dark: soft light drifts behind the app (slowly; it should be hard to notice moving), no banding, AMOLED and High contrast stay black.
2. Settings > Motion and effects: switch particles Off/Embers/Dust/Snow, spotlight, ambient light; each applies at once. Presets change the particles (Dusk = snow).
3. Hover a primary button: one band of light, a drift of at most 4px toward the pointer, springs back on leave. Gallery > Alive layer: tilt card leans and the glare follows.
4. Minimize, unfocus, focus the window: the light stops and resumes without a jump. On a laptop at 20% battery unplugged (Windows), it stops.
5. Gallery > Alive layer > Simulate a slow computer: one toast, step 1 of 3; again: step 2, pointer effects off, no second toast; Settings > Turn effects back on.
6. Lite on: no canvas, no sheen or tilt, glass themes turn solid. Reduced motion: the light holds still, nothing follows the pointer.
7. Turn interface sounds on: clicks, switches, a success toast and launch are audible and quiet; nothing plays with sounds off.
8. WebKitGTK: blur lighter, `linear()` spring may fall back to the cubic-bezier (fine), no battery pause; WebView2: everything.

## Manual check (P1)
1. `git tag pre-ui1`, apply the zip.
2. `pytest`: the only failures are the 8 listed in the P1 report, which also fail on the stable tree.
3. Start the app with your existing config. Your teal `#0f7f8c` and Inter stay; the neutrals change. If you had colors, Settings > Theme shows "My theme".
4. Press Alt+1 for Ember, then Alt+2 to 6 and Ctrl+Alt+Left and Right. Each is a soft crossfade.
5. Top bar chip: open it, arrows, Enter, Esc. Ctrl+K, type "preset".
6. Settings > Theme > Customize: drag tint and scale, walk to another page, Esc puts everything back. Set accent `#000080`: Save turns off and says why.
7. Save a theme, export it, delete it, import the file. Import a hand-edited file with a `"css"` key: refused.
8. Instance page > Settings > Look for this instance: pick Dusk, the page changes, leave, it returns. Chip > Return to default.
9. Glass Dark in the real webview: the sheen on cards, blur, Reduce transparency.

## Manual check (P2)
1. `git tag pre-ui2`, apply the zip, delete nothing.
2. `pytest`: only the 8 known `release_info` failures.
3. Settings > About > Design gallery. Walk the seven tabs in Dark, Light, Glass Dark and High contrast (selects in the header). At 900, 1100 and 1400 px nothing scrolls sideways.
4. Menus tab: open Instance actions with the mouse, then with Tab + ArrowDown. Type `m`, ArrowRight, ArrowLeft, Esc: focus is back on the button. Minecraft version: type `1.19`, Enter. Right click the dashed box; Shift+F10 on it.
5. Controls tab: every select opens our list, not the system's. Typing a letter on a closed select changes it. Drag the sliders, hold a switch, the stepper buttons (hold to repeat), open the color field, drop a PNG and a JPG on the dropzone.
6. Overlays: each dialog shape, Esc on each; toasts: hover stops the line, swipe one away, Ctrl+Z after "Success with Undo".
7. Real webview (WebView2, WebKitGTK): the dialog backdrop blur (2px on WebKitGTK), the select list position near the window edge, dragging in the color field, drag and drop on the dropzone.

## P9: polish and QA
Touched: every stylesheet (token names), `index.html`, `app.js`, `color_core.js`, `controls.js` (tabs), `play.js`, `shortcuts.js`, `particles.js`, `mock_health.js`, `home/scene.js`, `instance/overview.js`, `security.js`, `settings.js`, `en.json`, `core/appearance_schema.py` (names only). No bridge, route, schema or on-disk change.
- Deleted: `ui/css/compat.css` (and `ui/js/hero/mood.js`, if the P6 delete was missed). Renamed: none. New: `tools/ui_qa.py`, `tests/test_ui_import_fuzz.py`, `docs/screenshots/{home,instance,discover}.png`.
- Aliases: 112 uses renamed (`--surface` 7, `--surface-hover` 5, `--text` 20, `--text-dim` 32, `--focus-ring` 8, `--accent-contrast` 8, status 34); no `--glass-fill/edge/hi` were left. Dead CSS: 19 rules, listed in DESIGN.md > P9.
- Tests changed: `test_ui_compat.py` rewritten (old names must be absent, shim must be gone, every `var()` declared); `test_theme_browser.py::test_old_token_names_still_resolve_inside_the_hero` is now `test_tokens_resolve_inside_the_hero` (reads `--text-1`). `perf_budget.py`: waits for the live page, not the ghost of the old one, and passes `splash=0` (it measured the splash's 700 ms hold and a lingering ghost before).
- Strings: 1 added (`security.nothing_needs_attention`), 1 removed (`shortcuts.search_or_run_a_command_ctrl`), 1 changed (`home.played_recently` is "{when} · {played}").

### Before (pre-overhaul tree, VortexMCStable) and after (P9), same machine, headless Chromium, software WebGL
| Check | Before | After | Note |
|---|---|---|---|
| Backend import / ready / idle RSS | 193 / 286 ms / 50.9 MB | 192 / 277 ms / 48.7 MB | unchanged, as it should be |
| First paint / usable (mock, no splash) | 120 / 383 ms | 144 / 556 ms | before P9's route preload: 480 or 880 ms |
| Start-up requests / decoded size | 143 / 628 KB | 199 / 1007 KB | 47 stylesheets, fonts 76 KB, en.json 148 KB |
| Page switch cold / warm / warm p95 | 45 / 20 / 95 ms | 81 / 32 / 148 ms | includes the entrance; the old page no longer blocks |
| 600 mods scroll / 5000 console lines | 60 fps (p95 17.4 ms) / 59.8 fps (worst 26 ms) | 60 fps (p95 16.8) / 60 fps (worst 21 ms) | windowed: 17 rows in the DOM |
| Discover search with a 150 ms backend | 331 ms | 331 ms | |
| Idle CPU, Home, figure at rest | 1.7% | 2.5% | budget 5% |
| Idle CPU, Home, figure awake (12 s after a touch) | 51% | 74% | SwiftShader; GPU not measured |
| Idle CPU, other page / Lite | 0.0 / 0.0% | 1.0 / 0.0% | ambient light behind the page |
| JS heap after start | 4.3 MB | 4.8 MB | Home 8.2 MB with the figure |
| axe (wcag2a/aa, 2.1, 2.2aa, best practice), 10 pages x 4 themes | 0 | 0 (63 before the P9 fixes) | |
| Pseudo-locale +40%, all pages, 900/1100 | not run | 0 overflows (3 before the P9 fixes) | `tools/ui_qa.py crawl` |
| Strings outside `t()` / missing keys | 0 / 0 | 0 / 0 | 1749 -> 2472 keys |
| `innerHTML`-type sinks, `eval`, inline script/style/handlers, remote URLs in CSS/HTML | 0 | 0 | CSP unchanged; no CSP report in any crawl |
| Theme/preset/skin import fuzz | none | 600 hostile files + 15 bad pictures refused or clean | found: bidi marks in names (fixed) |
| Crawl: errors, raw keys, `undefined`, broken images (12 runs, about 40 pages each) | n/a | 0 | |
| Monkey: 264 random clicks, Esc on each | n/a | 0 errors, 0 stuck dialogs | `tools/ui_qa.py monkey` |
| Motion: animated properties / anything moving with reduced motion or Lite | n/a | transform, opacity / none | rAF 0 with reduced motion and Lite |
| Test functions | 1043 | 1202 | 8 fail before and after P9 (release_info values, see STATE); the old tree fails them too |

## Manual check (P9)
1. `git tag pre-ui9`, apply the zip, delete `vortexmc/ui/css/compat.css` (and `vortexmc/ui/js/hero/mood.js` if it is still there).
2. `pytest`: only the 8 `release_info` tests fail, as before P0.
3. Every page in Dark, Light, Glass Dark and High contrast at 900, 1100 and 1400: nothing looks different from P8 except the items below. Colors that went missing would show as black text or transparent fills.
4. Home with Settings > Home > figure off: Launch sits at the bottom of the hero, not over the title.
5. Start the app with the mouse: Launch has no focus ring; press Enter: it launches. Settings in a long language (`?mock=1&pseudo=1`): segmented controls wrap, the instance tab row scrolls to the chosen tab.
6. Turn a mod off: its name is grey, not faded. Security with Discord or updates off: "Nothing needs attention".
7. On WebView2 and WebKitGTK: the Home figure, glass, the theme crossfade and a page switch (the brief's degrade report: none of this was seen on a real webview).


## P10: world transfer and world trash (feature + UI, the one phase with backend code)
Backend, all new: `services/{world_facts,world_copy,world_trash,world_trash_recover,world_trash_clock,world_transfer}.py`, `api_world_transfer.py` (7 bridge methods: `plan_world_transfer`, `start_world_transfer`, `undo_world_transfer`, `list_world_trash`, `restore_world_trash`, `purge_world_trash`, `empty_world_trash`). Additive edits: `game.py` (build + `maintain` steps), `app_services.py` (notices, hourly clock, poke on settings), `removal.py` (optional `world_trash`), `trash.py` (skips `trash/worlds`), `notifications.py` (kind `trash`, action `open_world_trash`), `core/config.py` (`world_trash.keep_days` 1-30, `max_gb` 1-2000), `api.py`, `api_worlds.py` (docstring). No existing signature, route or on-disk format changed; `trash/worlds/` is a new folder.
Behavior change asked for by the brief: `delete_world` sends the world to the world trash whatever the mode, and returns `world_trash: true`. Old world items already in the generic trash stay there and restore as before.
UI: new `components/{world_row,transfer_sheet,transfer_view}.js`, `pages/instance/worlds_tools.js`, `pages/trash/{items,worlds,world_restore}.js` (the old `pages/trash.js` body moved to `trash/items.js`), `css/worldmove.css`, `mock_worldmove.js`. Changed: `pages/instance/worlds.js` (checkboxes, menu, drag, focus kept across redraws), `components/removal.js` (world flow), `pages/trash.js` (tabs), `pages/settings/{storage,sections}.js`, `components/{notify_item,task_row}.js`, `pages/design/data.js`, `mock{,_play,_feel}.js`, `index.html` (one stylesheet), `i18n/en.json`.
- Deleted or renamed: none (strings: removed `instance_worlds.delete_title`, `instance_worlds.open_title_folder`, `removal.deleted_title`, `removal.moved_title_to_the_trash`).
- Worlds row: the folder and trash icon buttons moved into the "Actions for <world>" menu; Back up stays a button.
- Mock: `&worlds=fixtures` adds newer, older, modded, huge and linked worlds; corrupted level.dat (Old Save) and name clashes exist by default; the world trash starts with 4 items (one leaves in 2 h, one from a removed instance); `&worldtrash=empty`, `&transfer=fail`, `&volumes=two` (moves go through the world trash).
- Tests: `tests/test_world_trash.py`, `tests/test_world_transfer.py`, `tests/worldmovefx.py` (fake clock, fake volumes).

### P10a: Horizon world transfer
Horizon was left out of P10 because its save folder was undocumented. Measured on Pablo's machine: `<instance>/minecraft/saves/<world>` with the vanilla layout (`level.dat`, `dimensions/minecraft/*/region|poi|entities`); a 26.2 world (DataVersion 4903) is listed and opens, and Horizon rewrites it to 5023. Changed: `services/{world_transfer,worlds,world_trash}.py` (Horizon gates removed, `_horizon_flags`, block `horizon_newer`), Worlds tab on Horizon (`pages/instance/{views,worlds,overview,backups,worlds_tools}.js`), `components/{transfer_sheet,transfer_view,world_row}.js`, `pages/trash/world_restore.js`, mocks, en.json (removed `transfer.block_horizon`, `transfer.horizon_note`). Tests changed, intent updated: `test_worlds.py::test_horizon_shares_the_worlds_list_but_not_the_server_list`, `test_instances_browser.py` Horizon tab list, `test_world_transfer.py` bad-arguments test; new `tests/test_world_transfer_horizon.py`. Unchanged: Horizon servers list and whole-instance backups stay off.

## Manual check (P10)
1. Instance > Worlds: tick two worlds, Copy to... another instance and to a second one; the Downloads panel shows speed and time left; Undo puts the copies in Trash > Worlds.
2. A real cross-volume Move: point a second instance's folder at another disk (or data folder on another drive), Move a world there, check the source is in Trash > Worlds as "Moved away", Undo brings it back.
3. Start the launcher with `VORTEX_WORLD_TRASH_SECONDS=300`, delete a world: the bell says it leaves "tomorrow", after 5 min (one minute later at most) it is purged and the bell says so. Then set Settings > Storage > World trash to 1 day and set the system clock 25 h ahead: purged on the next start.
4. With the game running in the target, the sheet says "Stop the game in X first"; with the world open in the source, "is open in the game".
5. Drag a world onto the shelf (Shift for Move); then do the same with only the keyboard: Tab to the ellipsis, Enter, arrows, Enter; Esc returns focus.
6. On WebView2 and WebKitGTK: drag and drop, the sheet growing from its button, glass themes behind the sheet.

## Session 2: tokens and Theme Lab
No saved format changes. New `ui.page_accents` ({route id: #hex}) starts `{}` for everyone, so no migration step and no version bump. Motion tokens moved from `css/motion.css` to `css/tokens.css` (same names, same values). New route `/themelab` (`pages/themelab.js`), strings `lab.*`. `tests/test_old_settings_render.py` is the old-settings render test.
