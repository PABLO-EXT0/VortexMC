# U7 notes: Settings, Design, Security, health, updates, data folder

Headless logic in `crates/vx-ui/src/u7/*` (one module per JS area, tests ported from the JS behaviour), the UI-thread glue in
`crates/vx-ui/src/pages_u7/mod.rs`, drawing in `crates/vx-ui/ui/settings.slint`. Four pages share one drawing: `settings`,
`security`, `design`, `themelab` (route `IData.page`), each a list of rows (`u7::Fld`) drawn by U5's `FormList`.

## What is in

| JS | Rust (`u7/`) | Tests |
|---|---|---|
| pages/settings.js, settings/sections.js | `sections` (11 subpages in 4 groups, `?section=` and old `?focus=`, search over the real rows, 40 hits) | unit, `tests/u7_pages.rs` |
| settings/{background,hero,java,launcher,layout,motion,setup,skin_source,storage,storage_usage,theme,presets,about}.js | `settings` (sheets, control keys, events, file checks, usage report) | unit: every ledger control writes its config key |
| settings/updates.js | `updates` (status, install after a confirmation, outcome banners) | unit |
| components/datafolder.js | `datafolder` | unit |
| pages/security.js, security/data.js, security/audit.js | `security` (verdict, protections, privacy, data tools with confirmations, audit filter and search, diagnostics preview) | unit |
| pages/design.js, design/*.js | `design` (14 tabs, theme/surface preview that is not saved, live tokens with contrast numbers, dialog and toast samples) | unit |
| pages/themelab.js, components/theme_editor*.js | `lab` (Theme Lab blocks, token table, the editor dialog on `theme_editor.rs`) | unit |
| components/health.js `initHealth` | `health` (re-check rounds after jobs end) | unit |
| `components/safemode.js`, severity words, fixes, Undo | U5's `u5/health.rs`, shared | U5's |

`ui/settings.slint`: the page (index with groups, search box, hits list, tab strip, header selects, live miniature) plus the `SData`
global. `instances.slint` changed in three places: `FormList` is exported, `IField` gained `swatch` / `flags` / `icons`, and the form
rows got an `actions` kind (a title, a sub line and small buttons; icon-only buttons keep their long label for screen readers).
`pages_u5` changed in a few lines: the controller got a `u7` field, the scope `u7` / `u7h` routes field events to `pages_u7`, the
`mount` / `unmount` / `redraw` match arms, and `dialog_close` runs an optional `on_close` hook (the theme editor puts the look back).

## Ledger

`python tools/rust_ledger/mark_u7.py` sets the rows (kept as the record). Of the 178 U7 rows (and 5 U3 rows whose bodies were
waiting for U7): **174 done** with a test, **4 `disputed` with the missing piece named** (same convention as U5):

| Row | Missing |
|---|---|
| `component/pages/settings/presets.js` | drag-to-reorder of user presets (the Move up / Move down buttons of the same row do it) |
| `component/pages/settings/layout.js` | drag-to-reorder of the tab rows (buttons do the same) |
| `component/pages/settings/preview.js` | hoverLook: pointing at a preset or theme repaints the app until the pointer leaves (no per-row hover events in the sheet). The miniature itself is done |
| `shortcut/key/presets/ArrowUp` | Alt+Up / Alt+Down on a focused preset row |

All 44 `setting_control` rows are done (two of them, `java/select` and `sections/select`, are `store.select` subscriptions the ledger's
regex counted; both behaviours are implemented and tested). So `cargo xtask uiledger check --upto U7` reports no U7 `todo` row; the four are `disputed`, needing the user's decision or the U9 input pass.

## RSS

Measured in the test process (`cargo test -p vx-ui --test u7_pages -- --nocapture`, debug build, software renderer, 1100x800), as U3 and
U5 did. The release app was not run here.

| State | RSS |
|---|---|
| test process, window shown, before any page | 54 MB |
| Settings, Security, Design, Theme Lab and the editor each opened once | 87 MB |
| after leaving, then 40 more visits of Settings > Storage | 87 MB (no growth) |

Every sheet is a plain list of rows (at most ~90 elements: Storage with a long usage report and the Design foundations tab are the
biggest), no pictures, no per-frame allocation; leaving a page drops its state (`Ctl::u7_unmount`) and a look preview is undone.
All five pages together cost about 33 MB on top of the bare window (the allocator keeps pages, so this is a ceiling, not a per-visit cost); the 180 MB budget is unaffected.

Note for U9: `tests/live.rs` (U3's glass test) failed once under the full parallel `cargo test -p vx-ui` (2048 anti-aliased title pixels differ) and passes alone; it does not touch U7.

## Things the next phases must know

- **Looks on screen**: `Ctl::repaint(ui)` applies a `ui` to the token table and the window (`Theme::apply` + `shell::paint`). `commit_ui`
  (store + `set_config`) does not repaint by itself; `Act::Ui` does both. A preview (`Act::Preview`) repaints without saving and the page
  undoes it on leave (`Page::dirty`).
- **Path box instead of a file dialog** (Decisions.md): background, skin, cape, flat picture, preset and theme import. U9 may swap in a
  dialog; the checks (`settings::file_loaded`, `pick_skin`) stay.
- **Backend events the page listens to**: `update`, `update_result`, `presence`, `trash`, `world_trash`, `accounts`, plus `task` (the
  re-check rounds, `pages_u7::init`). `game` and `health` stay U5's.
- **Not read**: the OS "reduce motion" preference (treated as off), Crit's regrouped settings pages.
- A test per page family exists, not one per pixel: U9 owns the golden comparison for these pages (no golden screenshots of Settings
  were captured by U0 for the native build; `docs/native-ui/golden/` is the spec to diff against).

## Review gate (run by hand)

1. Ledger rows have code and a test: every `test` in the 178 rows names a test that exists (`cargo test -p vx-ui u7::` and `--test u7_pages`).
2. Bridge names and argument order: `calls_match_the_js` in each module checks every call name against the JS source (`js_calls`) and the
   argument vector; `subpages_load_what_the_js_loaded` the load calls.
3. i18n keys, copy, states: `u7::tests::every_key_used_by_u7_exists` scans every key of `u7/` and `pages_u7/`; loading, error and empty
   states are in the sheets (skeleton note, red banner, "nothing recorded yet").
4. Consent, redaction, external links: clearing caches, forgetting sign-ins, clearing the audit log, deleting a preset or theme, installing an
   update and starting setup all ask first (`data_tools_ask_before_acting`, `available_offers_install_after_a_confirmation`); diagnostics
   show exactly what goes into the file before saving; tokens are never rendered (the page only shows a count).
5. Config files readable by the previous build: the same keys (`ui.*`, `launcher.*`, `downloads.*`, `trash.*`, `world_trash.*`) through the
   same `set_config` patches; nothing new is stored (`controls_write_the_same_keys`).
6. Error messages: the backend's message goes to a toast or a red banner unchanged.
7. No backend crate and nothing under `vortexmc/ui` changed.
8. No JS test dropped: the Python UI tests are U9's `test` rows.
9. RAM numbers above; release number pending (U9's gate).
10. One extra tree followed (merged into `vortexmc-native-ui-port-840932`).

Defects found while building and fixed: `check_updates` was missing from the launcher toggle arm of the event match (caught by the control
table test); two ledger source lines counted as `select` controls were really `store.select` subscriptions (now implemented and tested);
clippy flagged a needless borrow in U6's `pages/dialogs.rs`, fixed with the merge. Designed around: the theme editor's Save takes the editor
before it closes the dialog, so the dialog's on-close hook does not undo the look that was just saved. None open.
