# UI inventory (redesign baseline)

Read from commit 48f68aa. Mechanical numbers come from `tools/ui_inventory.py --stdout`; the bridge table is generated from `@bridge` methods and the UI source. Older notes: `docs/UI_INVENTORY.md` (P0, pre-overhaul), `docs/UI_INVENTORY_DATA.md`.

Size: 65 stylesheets (3,435 lines, 279 KB; 16 of them in `css/layouts/`), 279 JS modules (257 without mocks, 18.7k lines), 184 custom properties, 1,007 classes, 13 routes, 80 components, 247 bridge methods, 2,719 strings, 67 icons. Start-up loads 250 requests, ~1.25 MB decoded, 65 stylesheet links, no bundle.

## 0. Redesign checklist (Session 3)
Ticked when the page was rebuilt, screenshotted at 900/1100/1400, tested and committed.
- [x] Shell: bundle + lazy chunks (`dist/`), no bridge polling, `#/home` alias. Sidebar, header, router, splash, toasts and dialogs kept (already on tokens, focus and reduced motion rules).
- [x] Home `#/`: hero height capped (finding 28), side column beside the hero from a 960 px window (finding 14); every piece in `home` registry entry still shown (banner, hero, launch, changelog, stats, servers, account, status, instances, horizon, community, broken); `?focus=updates` link.
- [x] Instances `#/instances`: sort and view moved to the header row; search, filters, import menu, new instance, grid/list, empty state, broken-folders notice.
- [x] Settings `#/settings`: all 11 sections reachable (appearance, layout (now "Interface"), home, motion ("Motion and accessibility"), launcher, java, downloads, storage, security, updates, about); search; live preview; Background moved into Appearance; Reduce motion/transparency moved into Motion and accessibility; `?section=` and `?focus=` links.
- [x] Accounts `#/accounts`: the add-a-profile card takes its own row (no hole beside Microsoft/Ely.by). Reviewed at 900/1100 in dark; nothing else changed.
- [x] Instance Content/Mods tab: row actions keep the first line in a narrow list (was a blank third line per row).
- [x] Instance Health and Worlds tabs: Repair text no longer squeezed to ~120 px in the side column; Worlds split starts at 960 px so a world is one line.
- [x] Reviewed at 900/1100 (dark), no defect found, unchanged: Discover (mods tab), Horizon (runtime), Instance Overview/Screenshots/Console/Settings, Packs, Trash, Security, Skin (empty state only).
- [x] Discover Modpacks tab and filters panel: the Source filter (three options) spans two columns instead of wrapping. Horizon Dedicated server tab and Skin with an account reviewed, unchanged.
- [x] Prism Layout (`prismlayout`), shell and main window: toolbar, news bar, status bar, grouped instance view, instance toolbar, context menus. Every route still opens (as a window). Also: instance window with Prism-native pages (log, version, mods, packs, notes, worlds, servers, screenshots, settings) plus VortexMC's pages, New Instance and Download dialogs with project pictures, Prism's Settings and Accounts pages plus VortexMC's sections, movable and resizable dialogs, menu bar, News, credits. Remaining differences: `docs/layouts/prism/FIDELITY.md`.
- [ ] Still not reviewed: Horizon instance tabs (mock seed 1 has no Horizon instance), `#/horizon-project` (needs a Horizon instance's Discover page), Downloads panel. `#/design` seen: its 17-tab strip scrolls with no hint at 1100 px (shared `tabs` component, dev gallery; left).

## 1. Pages and routes (frozen)
| Route | Id | Nav | Parent | Module | Parts |
|---|---|---|---|---|---|
| `#/` | home | yes | | `pages/home.js` | `pages/home/{scene,scene_data,launch,quick,quickplay,status,status_panel,side,servers,horizon,info,update,plain,compose,actions}.js`, `hero/*`, `splash/*` |
| `#/instances` | instances | yes | | `pages/instances.js` | `pages/instances/{card,query,new,fast,importwizard,import_loader,lazy}.js` |
| `#/horizon` | horizon | yes | | `pages/horizon.js` | `pages/horizon/{server,gate}.js` |
| `#/discover` | discover | yes | | `pages/discover.js` | `pages/discover/{filters,install,versions,horizon,target,results}.js` |
| `#/accounts` | accounts | yes | | `pages/accounts.js` | `pages/accounts/{rows,microsoft,elyby,dev}.js` |
| `#/settings` | settings | yes | | `pages/settings.js` | 11 sections, see 2 |
| `#/instance?id=&tab=&focus=` | instance | no | instances | `pages/instance.js` | tabs overview, mods/content, worlds, screenshots, console, health, settings; Horizon: overview, mods, worlds, screenshots, settings |
| `#/packs?id=&tab=` | packs | no | instances | `pages/packs.js` | `pages/packs/{resource,shader,row,head}.js` |
| `#/horizon-project` | horizon-project | no | discover | `pages/horizon_project.js` | |
| `#/skin` | skin | no | accounts | `pages/skin.js` | |
| `#/security` | security | no | settings | `pages/security.js` | `pages/security/{data,audit}.js` |
| `#/trash?tab=worlds` | trash | no | settings | `pages/trash.js` | `pages/trash/{items,worlds,world_restore}.js` |
| `#/design` (`?tab=`, 17 tabs) | design | no | settings | `pages/design.js` | dev gallery, linked from Settings > About |

Other surfaces: splash (`splash/*`), first-run wizard (`components/wizard/*`: welcome, look, folder, profile, import, instance, done), notifications bell, Downloads pill/panel/stopped list, task tray, account menu, preset chip, command palette (`palette*.js`), shortcuts dialog, lightbox, toasts with Undo, dialogs (shapes modal, wide, drawer, sheet; 42+ call sites), world transfer sheet, import wizard, login dialog, risk/external/safe-mode dialogs, drawn title bar + resize grips.
Query params: `?focus=updates|trash|setup|presets`, `?section=`, `?instance=ID&q=` (Discover), `#/instance?...&focus=console|issues`.

## 2. Settings (all reachable from `#/settings?section=`)
Search box reads real rows of all subpages. Sections (`pages/settings/sections.js:60`):
| Section | Controls (name/key) | Source |
|---|---|---|
| appearance | presets list (built-in Ember, Glass Dawn, Deep Current, Moss, Monochrome, Dusk + saved), save/import preset (`preset-save`, `preset-import`), theme cards, accent picker + hex (`accent-picker`, `accent-hex`), surface (`surface`), glass intensity/blur (`glass`, `glass-blur`), tint auto/hue/strength (`tint-auto`, `tint-hue`, `tint-strength`), saved themes edit/rename/duplicate/delete/export/import, Customize editor (`te-*`), Reset appearance | `settings/{presets,theme}.js`, `components/theme_editor*.js`, `presetchip.js` |
| layout | **app layout cards (15)**, navigation sidebar/top (`nav`), compact sidebar (`nav_compact`), drawn title bar (`title_bar`), tab order/hide (`tabs_order`, `tabs_hidden`), density, corner radius, font, reduce motion, reduce transparency | `settings/layout.js` |
| home | Lite (`lite`), splash, home scene (`hero`), player model (`hero_skin`); skin source account/custom/flat, variant, cape, track cursor outside window, community URL; background image/blur/dim | `settings/{hero,skin_source,background}.js` |
| motion | follow system motion, pointer effects, interface sounds, volume, test sound | `settings/motion.js` |
| launcher | minimize on launch, tray, close to tray, Discord RPC + detail, start on last/home, prefetch | `settings/launcher.js` |
| java | installed runtimes list, install major, remove | `settings/java.js` |
| downloads | max parallel, resume ask/auto/off | `settings/java.js` (downloadsSection) |
| storage | Setup re-run, disk usage, trash keep days / max MB, world trash keep days / max GB, data folder | `settings/{setup,storage,storage_usage}.js`, `components/datafolder.js` |
| security | link to `#/security` | `sections.js` |
| updates | check for updates (`check_updates`), install | `settings/updates.js` |
| about | version, paths, open folders, log tail, demo task, Design gallery link, diagnostics export | `settings/about.js` |

## 3. Themes, customization
- Themes (`THEMES`): dark, light, amoled, glass-dark, glass-light, high-contrast (`css/themes/*.css`, mirrored in `NEUTRALS` in `color_core.js`).
- Fonts (`FONTS`): onest, system (Inter), atkinson, native, humanist, geometric, rounded, serif, mono.
- Look values (`THEME_RULES`, `core/appearance_schema.py`): theme, accent, colors{}, density, radius 0-24, font, glass_intensity, tint_hue/strength, warmth, surface_style auto|solid|frosted|glass, glass_blur/opacity/sat, border_strength, shadow_strength, ui_scale 80-130.
- Preset extras (`PRESET_RULES`): theme_id, tint_auto off|skin|backdrop|instance, bg_image/blur/dim, hero, hero_skin, sound, sound_volume, skin_source/file/variant, cape_file, flat_file.
- Saved records: `ui.themes`, `ui.presets` (max 32), `ui.instance_presets` (per-instance look binding, 256), `.vortextheme.json` v2 (v1 imports), `.vortexpreset.json`.
- Other ui keys: language, splash, lite, reduced_motion, reduced_transparency, follow_system_motion, pointer_effects, sound, nav, nav_compact, title_bar, tabs_order, tabs_hidden, palette_recent, instances_view, instances_sort, layout, bg_*, track_outside, community_url. Non-ui: launcher.*, downloads.*, trash.*, world_trash.*, session.*, window.*, onboarding.*. Retired keys (dropped on load): `RETIRED` in `appearance_schema.py`.
- Per-page accent override: **does not exist today** (the Home scene accent and instance accents were removed in P5/P6); the rules require it, so it is new work.
- Boot query / first paint: `main.py` `BOOT_LOOK` -> `preboot.js` -> `html[data-*]`; mock flags listed in `UI_INVENTORY_DATA.md`.

## 4. Keyboard shortcuts (`components/shortcuts.js:33`)
Ctrl/Cmd+K palette; Ctrl/Cmd+, Settings; Ctrl/Cmd+Z undo last delete/update (not while typing); Alt+1..9 switch preset; Ctrl+Alt+Left/Right previous/next preset; `?` shortcuts dialog; Esc closes top layer; Tab. In components: Alt+Up/Down reorder packs and presets, arrows/Home/End in tabs, menus, selects, listboxes, steppers, palette; Shift+F10 / ContextMenu opens a context menu; Enter on the Home figure waves; Ctrl/Cmd/Shift-click on instance cards is left to the browser.

## 5. Layouts and everything that belongs to each
The registry is `js/layouts/registry.js` (15 entries: vortex, crit, fastclient, lunar, prism, modrinth, curseforge, official, sklauncher, badlion, pcl, atlauncher, gdlauncher, console, minimal). Shared machinery: `js/layouts.js`, `js/layouts/thumb.js`, `pages/home/compose.js`, `css/layouts/base.css`, `css/layouts/kit.css`, `pages/settings/layout.js` (cards), `tests/test_layouts.py`, `tests/layoutfx.py`, `tools/layout_audit.py`.

| Layout | CSS (bytes) | Home class | Nav | Density | Look | Extra code |
|---|---|---|---|---|---|---|
| **vortex (keep)** | none | none | sidebar | comfortable | dark, amber | `home` tree in registry; the unscoped `css/home.css`, `shell.css` |
| crit | `layouts/crit.css` (11,148) | `home-crit` | sidebar | comfortable | amoled, green, glass | `home/info.js:41-60` `changelogCard('crit')` branch; `sidebar.js:63` `.nav-sep`; `accountmenu.js:27` `.account-kind`; `home/launch.js:21-23` `.launch-sub`, `.launch-pick-glyph` |
| fastclient | `fastclient.css` (3,722) | `home-fast` | sidebar | comfortable | solid, orange | `news()` region |
| lunar | `lunar.css` (2,917) + kit | `home-lunar` | sidebar | comfortable | frosted, green | |
| prism | `prism.css` (3,072) | `home-prism` | top | compact | solid, blue, r4 | |
| modrinth | `modrinth.css` (1,182) + kit | `home-modr` | sidebar | comfortable | solid, green, r16 | |
| curseforge | `curseforge.css` (889) | `home-cf` | sidebar | comfortable | solid, orange | `home-cf-row` |
| official | `official.css` (1,030) | `home-off` | top | comfortable | solid, green, r2 | |
| sklauncher | `sklauncher.css` (1,871) | `home-sk` | top | compact | solid, yellow | `home-sk-dock` |
| badlion | `badlion.css` (1,281) + kit | `home-bad` | sidebar | comfortable | glass, blue | |
| pcl | `pcl.css` (1,854) | `home-pcl` | top | comfortable | **light**, blue | `home-pcl-panel` |
| atlauncher | `atlauncher.css` (1,196) | `home-atl` | top | comfortable | solid, blue | |
| gdlauncher | `gdlauncher.css` (2,094) + kit | `home-gdl` | sidebar | comfortable | frosted, blue | |
| console | `console.css` (1,348) | `home-con` | top | compact | amoled, green, r0, mono look | |
| minimal | `minimal.css` (646) + kit | `home-min` | sidebar | compact | amoled | |

Shared layout hooks outside `css/layouts/` (stay or get simplified, see LAYOUT_REMOVAL_PLAN.md):
- `index.html:2` `data-layout="vortex"`, `index.html:58-73` 16 stylesheet links.
- `js/preboot.js:88,119` layout regex and query; `main.py:40-41` boot query; `core/config.py:79-81,90,111` `LAYOUTS`, default, `_enum(*LAYOUTS)`.
- `js/mock.js:23,37`, `js/pages/home.js:17,41-42` (`layoutOf`, `composeHome`), `pages/home/scene.js:97` (`parts` for moving Launch), `components/topbar.js:15-17` back/forward buttons (`.topbar-steps`, shown only by some layouts), `components/sidebar.js` `railTip` (needed by compact rail and top tabs, not layout specific), `css/shell.css:98-103` `--nav-top-h`, `css/hero.css:29` container query for narrow hero.
- i18n: `layouts.*` keys (en.json:1589-1597, 2707-2720), `whatsnew.v108_more_layouts`, `whatsnew.v105_glass_layouts`; CHANGELOG.md lines 10-19, 48; docs/DESIGN.md, docs/STATE.md, docs/UI_MIGRATION.md mentions.
- Tests mentioning layouts: `tests/test_layouts.py` (336 lines), `tests/layoutfx.py`, `tests/test_system_browser.py:49` (section list, stays), `tests/test_theme_browser.py`, `tests/test_trust_features.py`, `tests/test_release_notes_feed.py`; `tools/layout_audit.py`; `tools/ui_qa.py` mentions only "layout" section.

## 6. Events (frozen)
Emitted and listened: `accounts console downloads game health login notifications presence task trash update update_result world_trash` via `window.__vx_emit` (`api.js:15`).

## 7. Bridge calls the UI uses (247 methods, all called from UI JS)
Bridge readiness: `api.js` `ready()` polls every 40 ms (`api.js:49`) as well as listening for `pywebviewready`, and `call()` polls 50 ms for a missing method (`api.js:68`). Rules ask to remove polling.
### `api.py`
| Method | Arguments | Called from (`ui/js/`) |
|---|---|---|
| `app_info` | `` | app.js, pages/accounts/dev.js |
| `get_config` | `` | app.js, theme.js |
| `set_config` | `patch` | pages/settings/java.js, pages/settings/launcher.js, pages/settings/storage.js, pages/settings/updates.js, theme.js |
| `get_paths` | `` | pages/settings/about.js |
| `open_folder` | `which` | components/datafolder.js, components/palette_items.js, pages/home/actions.js, pages/instance/export.js, pages/security/data.js, pages/settings/about.js, pages/settings/theme.js, pages/settings/updates.js |
| `get_log_tail` | `limit=200` | pages/settings/about.js |
| `list_tasks` | `` | app.js |
| `start_demo_task` | `seconds=3` | pages/settings/about.js |
| `cancel_task` | `task_id` | components/login.js, components/task_row.js, components/transfer_sheet.js, pages/instance/horizon_prepare.js, pages/instances/importwizard.js |
| `report_ui_error` | `message, stack=""` | app.js, hero/stage.js |

### `api_accounts.py`
| Method | Arguments | Called from (`ui/js/`) |
|---|---|---|
| `list_accounts` | `` | app.js |
| `add_offline_account` | `name` | components/wizard/profile.js, pages/accounts.js |
| `remove_account` | `account_id` | pages/accounts/rows.js |
| `set_active_account` | `account_id` | components/accountmenu.js, pages/accounts/rows.js, pages/home/side.js |
| `sign_out_account` | `account_id` | pages/accounts/rows.js |
| `start_microsoft_login` | `account_id=None` | components/login.js |
| `sign_in_elyby` | `username, password, code=None, account_id=None` | components/elyby_login.js |
| `open_microsoft_login` | `` | components/login.js |
| `get_account_skin` | `account_id` | auto_tint.js, components/skinhead.js |
| `get_skin_profile` | `account_id` | hero/stage.js, pages/skin.js |
| `upload_skin` | `account_id, data, variant` | pages/skin.js |
| `set_skin_variant` | `account_id, variant` | pages/skin.js |
| `reset_skin` | `account_id` | pages/skin.js |
| `set_cape` | `account_id, cape_id=None` | pages/skin.js |

### `api_app.py`
| Method | Arguments | Called from (`ui/js/`) |
|---|---|---|
| `get_integrations` | `` | pages/home/update.js, pages/settings/launcher.js, pages/settings/updates.js |
| `get_release_notes` | `version` | pages/home/info.js |
| `check_for_updates` | `` | components/palette_items.js, pages/settings/updates.js |
| `install_update` | `` | pages/settings/updates.js |
| `report_startup` | `marks` | startup.js |
| `window_action` | `action` | components/titlebar.js |
| `window_resize` | `width, height` | components/titlebar.js |
| `quit_app` | `` | components/palette_items.js, pages/settings/updates.js |

### `api_appearance.py`
| Method | Arguments | Called from (`ui/js/`) |
|---|---|---|
| `export_theme` | `name` | pages/settings/theme.js |
| `import_theme` | `text` | pages/settings/theme.js |
| `export_preset` | `preset_id` | pages/settings/presets.js |
| `import_preset` | `text` | pages/settings/presets.js |
| `set_background` | `data` | pages/instance/screenshots.js, pages/settings/background.js |
| `clear_background` | `` | pages/settings/background.js |
| `reset_appearance` | `` | pages/settings/sections.js |

### `api_content.py`
| Method | Arguments | Called from (`ui/js/`) |
|---|---|---|
| `search_content` | `params` | pages/discover.js |
| `list_content_categories` | `kind` | pages/discover/filters.js |
| `list_content_versions` | `source, project_id, kind, mc_version="", loader="", all_versions=False` | pages/discover/versions.js, pages/modpacks/flow.js |
| `plan_content_install` | `instance_id, source, project_id, kind, version_id="", world=""` | pages/discover/install.js |
| `install_content` | `instance_id, source, project_id, kind, version_id="", world="", force=False` | pages/discover/install.js |
| `list_installed_content` | `instance_id` | pages/discover.js |
| `list_instance_worlds` | `instance_id` | pages/discover/install.js |
| `open_content_page` | `url, confirmed=False` | components/external.js |

### `api_feel.py`
| Method | Arguments | Called from (`ui/js/`) |
|---|---|---|
| `list_downloads` | `` | components/downloads.js |
| `resume_downloads` | `group=None` | components/downloads.js |
| `pause_download` | `task_id` | components/task_row.js |
| `dismiss_downloads` | `group` | components/downloads.js |
| `list_trash` | `` | pages/settings/storage.js, pages/trash/items.js |
| `restore_trash` | `item_id, on_conflict="ask"` | components/health.js, components/removal.js, pages/instance/horizon_mods.js, pages/instance/screenshots.js, pages/trash/items.js |
| `purge_trash` | `item_id` | pages/trash/items.js |
| `empty_trash` | `` | pages/trash/items.js |
| `get_storage_usage` | `` | pages/settings/storage_usage.js |
| `prefetch` | `kind, ref` | prefetch.js |
| `cancel_prefetch` | `kind, ref` | prefetch.js |
| `save_session` | `session` | session.js |

### `api_game.py`
| Method | Arguments | Called from (`ui/js/`) |
|---|---|---|
| `list_versions` | `refresh=False` | components/wizard/instance.js, pages/discover.js, pages/instances/new.js |
| `list_instances` | `` | components/health.js, components/palette.js, components/transfer_sheet.js, components/wizard/instance.js, pages/discover.js, pages/home.js, pages/horizon_project.js, pages/instance/worlds_tools.js, pages/instances.js, pages/trash/world_restore.js |
| `get_instance` | `instance_id` | auto_tint.js, components/play.js, pages/instance.js, pages/instance/loader.js, pages/packs.js |
| `create_instance` | `spec` | components/wizard/instance.js, pages/instances/new.js |
| `update_instance` | `instance_id, patch, confirmed=False` | components/health.js, pages/instance/horizon.js, pages/instance/performance.js, pages/instance/settings.js |
| `instance_delete_info` | `instance_id` | components/removal.js |
| `delete_instance` | `instance_id, mode="trash"` | components/removal.js |
| `open_instance_folder` | `instance_id` | pages/instance/header.js, pages/instances/card.js |
| `launch_instance` | `instance_id, confirmed=False, quick=None` | components/play.js |
| `stop_instance` | `instance_id` | components/palette_items.js, components/play.js, pages/home/status.js |
| `get_console` | `instance_id, after=0` | console_store.js |
| `export_console` | `instance_id` | pages/instance/console.js |
| `list_java` | `` | pages/settings/java.js |
| `install_java` | `major` | pages/settings/java.js |
| `remove_java` | `runtime_id` | pages/settings/java.js |

### `api_health.py`
| Method | Arguments | Called from (`ui/js/`) |
|---|---|---|
| `check_health` | `instance_id` | components/health.js, pages/instance/issues.js |
| `health_summaries` | `instance_ids` | components/health.js |
| `fix_health_issue` | `instance_id, finding_id, fix_index` | components/health.js |
| `ignore_health_issue` | `instance_id, finding_id, reason` | pages/instance/issues.js |
| `unignore_health_issue` | `instance_id, finding_id` | pages/instance/issues.js |
| `repair_instance` | `instance_id` | pages/home/side.js, pages/home/status_panel.js, pages/instance/repair.js |
| `reinstall_loader` | `instance_id` | pages/instance/repair.js |
| `reset_instance_config` | `instance_id` | pages/instance/repair.js |
| `restore_instance_config` | `instance_id, backup` | pages/instance/repair.js |

### `api_home.py`
| Method | Arguments | Called from (`ui/js/`) |
|---|---|---|
| `get_onboarding` | `` | app.js |
| `set_onboarding_step` | `step` | components/wizard/folder.js, components/wizard/index.js |
| `finish_onboarding` | `skipped=False` | components/wizard/index.js |
| `restart_onboarding` | `` | pages/settings/setup.js |
| `get_data_folder` | `` | components/datafolder.js, components/wizard/done.js |
| `choose_data_folder` | `` | components/datafolder.js |
| `reset_data_folder` | `` | components/datafolder.js |
| `restart_app` | `` | components/datafolder.js |
| `list_notifications` | `` | components/notify.js |
| `mark_notification_read` | `notification_id` | components/notify.js |
| `mark_all_notifications_read` | `` | components/notify.js |
| `dismiss_notification` | `notification_id` | components/notify.js |
| `clear_notifications` | `` | components/notify.js |
| `list_home_servers` | `` | pages/home/servers.js |
| `add_home_server` | `name, address` | pages/home/servers.js |
| `remove_home_server` | `server_id` | pages/home/servers.js |
| `ping_home_servers` | `` | pages/home/servers.js |

### `api_home_media.py`
| Method | Arguments | Called from (`ui/js/`) |
|---|---|---|
| `set_custom_skin` | `kind, data` | pages/settings/skin_source.js |
| `clear_custom_skin` | `kind` | pages/settings/skin_source.js |
| `get_home_stats` | `` | pages/home/info.js |
| `get_cursor_support` | `` | hero/outside_cursor.js, pages/settings/skin_source.js |
| `get_cursor_position` | `` | hero/outside_cursor.js |

### `api_horizon.py`
| Method | Arguments | Called from (`ui/js/`) |
|---|---|---|
| `horizon_status` | `` | pages/home/horizon.js, pages/horizon.js |
| `horizon_check_update` | `` | pages/home/horizon.js, pages/horizon.js |
| `horizon_install` | `` | pages/horizon.js |
| `horizon_remove_build` | `build_id` | pages/horizon.js |
| `horizon_prepare` | `` | pages/horizon.js |
| `horizon_mods` | `instance_id` | pages/instance/horizon.js |
| `open_horizon_mods` | `instance_id` | pages/instance/horizon.js |
| `horizon_server_status` | `` | pages/horizon/server.js |
| `horizon_server_setup` | `spec` | pages/horizon/server.js |
| `horizon_server_start` | `` | pages/horizon/server.js |
| `horizon_server_stop` | `` | pages/horizon/server.js |
| `horizon_server_logs` | `` | pages/horizon/server.js |
| `horizon_server_command` | `text` | pages/horizon/server.js |

### `api_horizon_mods.py`
| Method | Arguments | Called from (`ui/js/`) |
|---|---|---|
| `horizon_registry_search` | `instance_id, query, kind, category="", sort="downloads"` | pages/discover/horizon.js |
| `horizon_registry_project` | `instance_id, project_id` | pages/horizon_project.js |
| `horizon_registry_install` | `instance_id, project_ids` | pages/discover/horizon.js |
| `horizon_check_updates` | `instance_id` | pages/instance/horizon_updates.js |
| `horizon_update_mods` | `instance_id, files=None` | pages/instance/horizon_updates.js |
| `horizon_rollback_mods` | `instance_id, change_id` | pages/instance/horizon_updates.js |
| `horizon_reveal_mod` | `instance_id, file` | pages/instance/horizon_mods.js |
| `horizon_sets` | `instance_id` | pages/instance/horizon_sets.js |
| `horizon_set_save` | `instance_id, name` | pages/instance/horizon_sets.js |
| `horizon_set_remove` | `instance_id, set_id` | pages/instance/horizon_sets.js |
| `horizon_set_switch` | `instance_id, set_id` | pages/instance/horizon_sets.js |
| `horizon_set_undo` | `instance_id` | pages/instance/horizon_sets.js |
| `horizon_pack_review` | `instance_id, project_id` | pages/instance/horizon_pack.js |
| `horizon_pack_install` | `instance_id, handle, confirmed` | pages/instance/horizon_pack.js |
| `horizon_pack_discard` | `handle` | pages/instance/horizon_pack.js |
| `horizon_pack_export_plan` | `instance_id` | pages/instance/horizon_pack.js |
| `horizon_pack_export` | `instance_id, version, with_settings` | pages/instance/horizon_pack.js |
| `horizon_configs` | `instance_id` | pages/instance/horizon_config.js |
| `horizon_config_read` | `instance_id, file` | pages/instance/horizon_config.js |
| `horizon_config_write` | `instance_id, file, text, sha` | pages/instance/horizon_config.js |
| `horizon_config_undo` | `instance_id, file, backup` | pages/instance/horizon_config.js |

### `api_horizon_native.py`
| Method | Arguments | Called from (`ui/js/`) |
|---|---|---|
| `horizon_native_view` | `instance_id` | pages/discover/horizon.js, pages/instance/horizon_mods.js |
| `horizon_native_add_file` | `instance_id` | pages/instance/horizon_mods.js |
| `horizon_native_add_folder` | `instance_id` | pages/instance/horizon_mods.js |
| `horizon_native_add_dropped` | `instance_id, name, data` | pages/instance/horizon_mods.js |
| `horizon_native_toggle` | `instance_id, file, on` | components/health.js, pages/instance/horizon_mods.js, pages/instance/horizon_prepare.js |
| `horizon_native_remove` | `instance_id, file` | pages/instance/horizon_mods.js |
| `horizon_native_review` | `instance_id, options=None` | pages/instance/horizon_prepare.js |
| `horizon_native_confirm` | `review_id, shown, accepted` | pages/instance/horizon_trust.js |
| `horizon_native_build` | `instance_id, token, options=None` | pages/instance/horizon_prepare.js |
| `horizon_native_set_profile` | `instance_id, profile` | pages/instance/horizon_prepare.js |
| `horizon_native_log` | `instance_id` | pages/instance/horizon_prepare.js |
| `horizon_instance_builds` | `instance_id` | pages/instance/horizon.js |
| `horizon_channel_status` | `instance_id, force=False` | pages/instance/horizon.js |
| `horizon_update_instance` | `instance_id` | pages/instance/horizon.js |
| `horizon_native_base_status` | `instance_id` | pages/instance/horizon_prepare.js |
| `horizon_native_move_base` | `instance_id, confirmed` | pages/instance/horizon_prepare.js |
| `horizon_convert_instance` | `instance_id, confirmed` | pages/instance/horizon_convert.js |

### `api_import.py`
| Method | Arguments | Called from (`ui/js/`) |
|---|---|---|
| `list_import_sources` | `` | components/wizard/importstep.js, pages/instances/importwizard.js |
| `pick_import_folder` | `` | pages/instances/importwizard.js |
| `review_source_import` | `source_id` | pages/instances/importwizard.js |
| `install_source_import` | `source_id, options` | pages/instances/importwizard.js |
| `discard_source_import` | `source_id` | pages/instances/importwizard.js |

### `api_loaders.py`
| Method | Arguments | Called from (`ui/js/`) |
|---|---|---|
| `list_loader_games` | `loader, refresh=False` | components/wizard/instance.js, pages/instances/new.js |
| `list_loader_versions` | `loader, mc_version, refresh=False` | components/loaderpicker.js |
| `set_instance_loader` | `instance_id, loader="", version=""` | pages/instance/loader.js |

### `api_media.py`
| Method | Arguments | Called from (`ui/js/`) |
|---|---|---|
| `list_screenshots` | `instance_id, limit=0` | pages/instance/overview.js, pages/instance/screenshots.js |
| `screenshots_signature` | `instance_id` | pages/instance/screenshots.js |
| `put_screenshot_thumb` | `instance_id, shot, data` | pages/instance/shots_thumbs.js |
| `delete_screenshot` | `instance_id, shot` | pages/instance/screenshots.js |
| `delete_screenshots` | `instance_id, shots` | pages/instance/screenshots.js |
| `save_screenshot_as` | `instance_id, shot` | pages/instance/screenshots.js |
| `export_screenshots` | `instance_id, shots` | pages/instance/screenshots.js |
| `open_screenshots_folder` | `instance_id` | pages/instance/screenshots.js |
| `list_servers` | `instance_id` | pages/home/launch.js, pages/instance/servers.js |
| `add_server` | `instance_id, name, address` | pages/instance/servers.js |
| `update_server` | `instance_id, index, name, address` | pages/instance/servers.js |
| `remove_server` | `instance_id, index` | pages/instance/servers.js |
| `ping_servers` | `instance_id, indices=None` | pages/instance/servers.js |

### `api_modpacks.py`
| Method | Arguments | Called from (`ui/js/`) |
|---|---|---|
| `pick_modpack_file` | `` | pages/modpacks/flow.js |
| `fetch_modpack` | `source, project_id, version_id` | pages/modpacks/flow.js |
| `review_modpack` | `handle` | pages/modpacks/flow.js |
| `discard_modpack` | `handle` | pages/modpacks/flow.js |
| `install_modpack` | `handle, options` | pages/modpacks/flow.js |
| `get_modpack_info` | `instance_id` | pages/instance/modpack.js |
| `check_modpack_update` | `instance_id` | pages/instance/modpack.js |
| `update_modpack` | `instance_id, version_id` | pages/instance/modpack.js |
| `preview_modpack_export` | `instance_id, options` | pages/instance/export.js |
| `export_modpack` | `instance_id, options` | pages/instance/export.js |

### `api_mods.py`
| Method | Arguments | Called from (`ui/js/`) |
|---|---|---|
| `list_mods` | `instance_id` | components/health.js, pages/instance/modpack.js, pages/instance/mods.js, pages/instance/overview.js |
| `set_mod_enabled` | `instance_id, path, enabled` | components/health.js, pages/instance/mods.js |
| `remove_mod` | `instance_id, path` | pages/instance/mods.js |
| `undo_mod_change` | `instance_id, change_id` | components/health.js, pages/instance/modpack.js, pages/instance/mods.js |
| `check_mod_updates` | `instance_id` | pages/instance/mods.js |
| `update_mods` | `instance_id, paths=None` | pages/instance/mods.js |
| `switch_mod_version` | `instance_id, path, version_id, force=False` | pages/instance/mods.js |

### `api_packs.py`
| Method | Arguments | Called from (`ui/js/`) |
|---|---|---|
| `packs_view` | `instance_id` | pages/packs.js |
| `pack_thumbnail` | `instance_id, pack` | pages/packs/row.js |
| `set_pack_enabled` | `instance_id, pack, enabled` | pages/packs.js |
| `reorder_packs` | `instance_id, packs` | pages/packs.js |
| `remove_pack` | `instance_id, pack` | pages/packs.js |
| `undo_pack_change` | `instance_id, change_id` | pages/packs.js |
| `check_pack_updates` | `instance_id` | pages/packs.js |
| `update_packs` | `instance_id, packs=None` | pages/packs.js |
| `switch_pack_version` | `instance_id, pack, version_id, force=False` | pages/packs.js |
| `add_pack_file` | `instance_id, kind` | pages/packs.js |
| `add_pack_dropped` | `instance_id, kind, name, data` | pages/packs.js |
| `set_active_shader` | `instance_id, pack` | pages/packs.js |
| `save_shader_preset` | `instance_id, name` | pages/packs.js |
| `apply_shader_preset` | `instance_id, preset_id` | pages/packs.js |
| `restore_shader_preset` | `instance_id` | pages/packs.js |
| `delete_shader_preset` | `instance_id, preset_id` | pages/packs.js |
| `shader_engine_offer` | `instance_id` | pages/packs/shader.js |
| `install_shader_engine` | `instance_id` | pages/packs.js |

### `api_perf.py`
| Method | Arguments | Called from (`ui/js/`) |
|---|---|---|
| `get_performance` | `instance_id` | pages/instance/performance.js |
| `apply_jvm_preset` | `instance_id, preset` | pages/instance/performance.js |
| `fast_mode_catalog` | `mc_version, instance_id=""` | pages/instance/fastmods.js, pages/instances/fast.js |
| `install_fast_mods` | `instance_id, slugs=None` | pages/instance/fastmods.js |
| `create_fast_instance` | `spec` | components/wizard/instance.js, pages/instances/new.js |

### `api_security.py`
| Method | Arguments | Called from (`ui/js/`) |
|---|---|---|
| `get_security_status` | `` | pages/security.js |
| `clear_caches` | `` | pages/security/data.js |
| `clear_stored_tokens` | `` | pages/security/data.js |
| `preview_diagnostics` | `` | pages/security/data.js |
| `save_diagnostics` | `handle` | pages/security/data.js |
| `list_audit_log` | `limit=200` | pages/security/audit.js |
| `clear_audit_log` | `` | pages/security/audit.js |
| `launch_safe_mode` | `instance_id` | components/safemode.js, pages/home/launch.js |
| `verify_instance_files` | `instance_id` | pages/instance/repair.js |
| `get_verify_report` | `instance_id` | pages/instance/repair.js |
| `pick_instance_zip` | `` | pages/modpacks/flow.js |
| `review_instance_import` | `handle` | pages/modpacks/flow.js |
| `install_instance_import` | `handle, options` | pages/modpacks/flow.js |

### `api_world_transfer.py`
| Method | Arguments | Called from (`ui/js/`) |
|---|---|---|
| `plan_world_transfer` | `source_id, worlds, target_ids, mode="copy"` | components/transfer_sheet.js |
| `start_world_transfer` | `source_id, worlds, target_ids, mode="copy", options=None` | components/transfer_sheet.js |
| `undo_world_transfer` | `undo_id` | components/transfer_sheet.js |
| `list_world_trash` | `` | pages/settings/storage.js, pages/trash/worlds.js |
| `restore_world_trash` | `item_id, instance_id="", on_conflict="ask"` | components/removal.js, pages/trash/world_restore.js |
| `purge_world_trash` | `item_ids` | components/removal.js, pages/trash/worlds.js |
| `empty_world_trash` | `` | pages/trash/worlds.js |

### `api_worlds.py`
| Method | Arguments | Called from (`ui/js/`) |
|---|---|---|
| `list_worlds` | `instance_id` | pages/home/launch.js, pages/instance/overview.js, pages/instance/worlds.js |
| `open_world_folder` | `instance_id, world` | pages/instance/worlds.js |
| `world_delete_info` | `instance_id, world` | components/removal.js |
| `delete_world` | `instance_id, world, mode="trash"` | components/removal.js |
| `backup_world` | `instance_id, world` | pages/instance/worlds.js |
| `backup_instance` | `instance_id` | pages/instance/worlds.js |
| `list_backups` | `instance_id` | pages/instance/worlds.js |
| `restore_backup` | `instance_id, backup_id` | pages/instance/backups.js |
| `delete_backup` | `instance_id, backup_id` | pages/instance/backups.js |
| `open_backups_folder` | `instance_id` | pages/instance/worlds.js |


Total: 247 `@bridge` methods; none unused by the UI.
