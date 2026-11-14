# vx-ui module map

Which `vx-ui` module owns which ledger rows (`docs/native-ui/ledger/*.json`, row counts from `tools/rust_ledger/gen_ui_ledger.py`).
One writer per module; a phase may only touch the modules listed for it. Crate layout is provisional until ADR 0001 is
accepted; the module names are not.

| Module (crate `vx-ui`) | Owns ledger rows | Phase | Rows |
|---|---|---|---|
| `app` (loop, window, tray, DPI, splash, single instance) | component `core/app,startup,preboot,session`, `splash/*` | U1 | 13 components |
| `bridge` (in-process client: method names, `{ok,data}` envelope, events) | `bridge_call/*` for U1 files, `event_use/*` | U1 | 10 calls, 2 events |
| `store` (state, tasks, config mirror) | `core/store.js`, `core/api.js`, `core/router.js`, `routes.js`; route `home` etc. as the router table | U1 | 14 routes |
| `i18n` | locale `en` and its 150 namespaces | U1 | 150 |
| `tokens`, `theme` (Theme global, 269 tokens, 6 themes, tint, glass emulation, auto-tint) | token, theme, `core/theme.js`, `auto_tint`, `glass_sheen`, `color_core`, `theme_audit` | U3 | 275 |
| `fonts`, `icons` | font (12 woff2, faces), `assets/icons.svg` | U1 | 20 |
| `motion`, `sound` | motion (62: durations, easings, keyframes, js drivers), sound (7 cues + engine) | U3 / U2 | 62 / 8 |
| `kit` (buttons, inputs, forms, select, listbox, menu, popover, dialog, toast, tooltip, vlist, colour picker, markdown, lightbox, dropzone, tasks and downloads, palette, shortcuts) | component `components/*` (47 in U2), dialog base, shortcut (45) | U2 | 47 + 45 |
| `shell` + `layouts::{vortex,prism,xmcl,crit,leather}` | layout (62), titlebar, topbar, rail, sidebar, `presetchip` | U3 | 62 + 19 |
| `presets` (engine, import and export, appearance) | preset (13), `preset_engine.js`, `presets.js` | U3 | 13 |
| `pages::themelab`, `theme_editor` | page themelab, component `theme_editor*` | U3 | 1 + |
| `pages::{home,accounts,skin}`, `skin_viewer`, `wizard` | page, `pages/home/*`, `pages/accounts/*`, `hero/*`, `components/wizard/*`, skin components | U4 | 3 pages, 52 components |
| `pages::{instances,instance}` | `pages/instances/*`, `pages/instance/*` (non-Horizon), console | U5 | 2 pages, 30 components |
| `pages::{discover,modpacks,packs,trash}`, import wizard, content cards | `pages/discover/*`, `pages/modpacks/*`, `pages/packs.js`, `pages/trash.js`, `contentcard`, `packreview`, `removal`, `transfer_*`, `updates` | U6 | 3 pages, 22 components |
| `pages::{settings,design,security}`, perf, health, updates, data folder, notifications | `pages/settings/*`, `pages/design/*`, `pages/security/*`, setting_control (44) | U7 | 3 pages, 40 components, 44 controls |
| `pages::{horizon,horizon_project}`, `pages/instance/horizon_*`, native-mod trust and consent | Horizon pages and components | U8 | 2 pages, 15 components |
| `tests` (visual regression, interaction, a11y, RAM and soak) | test (69 Python UI tests + the golden set), `golden/interactions.json` | U9 | 69 |

Cross-cutting rows (`dialog` 82, `bridge_call` 448, `event_use` 23) follow the phase of the file they come from; the
`phase` field on each row is the owner. Counts per phase: `cargo xtask uiledger report`; gate per phase:
`cargo xtask uiledger check --upto U<n>`.
