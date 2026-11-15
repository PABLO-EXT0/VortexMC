# U5 notes: Instances and the Instance page

Headless logic in `crates/vx-ui/src/u5/*` (one module per JS module, tests ported from the JS behaviour), the UI-thread glue in
`crates/vx-ui/src/pages_u5/*`, drawing in `crates/vx-ui/ui/instances.slint`.

## What is in

| JS | Rust (`u5/`) | Tests |
|---|---|---|
| instances/query.js | `query` (kind, match, sort with numeric/case-insensitive names, chip counts) | unit |
| instances/card.js | `card` (playtime words, hash, type mark, menu, effects) | unit |
| instances.js | `instances` (chips, count line, empty states, sort/view saved as `instances_sort` / `instances_view`) | unit, `tests/u5_pages.rs` |
| instances/new.js, fast.js | `new_instance` (kinds, form state machine, create calls, Fast list) | unit |
| console_feed.js, console_store.js, instance/console.js | `console` (bounded 5000-line buffer, merge by `seq`, replay after a hole, restart reset, level/search/follow/clear, crash banner) | unit (stream of 50 000 lines stays bounded) |
| instance/mods.js, mods_row.js | `mods` (chips, search, updates first, rows, provenance, calls, Undo) | unit, 300-mod render test |
| instance/worlds.js, worlds_tools.js, backups.js, servers.js | `worlds`, `backups`, `servers` | unit |
| instance/screenshots.js, shots_data.js, shots_thumbs.js | `screenshots` (filter, sort, day rows, columns, selection, thumbnail queue, bounded tile cache), `pics` | unit |
| instance/settings.js, performance.js, repair.js, issues.js, loader.js, modpack.js, export.js, fastmods.js, appearance.js | same names | unit |
| instance/header.js, overview.js, views.js, content.js, pages/instance.js | `header`, `overview`, `views`, `content` | unit |
| components/health.js (SEV, fixes, undo), safemode.js, removal.js, risk.js | `health`, `removal`, `settings::risk_dialog`: only what these pages call, same wording and call order | unit |

`ui/instances.slint` has three generic pieces carrying almost everything: `RowList` (virtual rows with picture, toggle, badges,
action buttons), `FormList` (sheet rows: text, number, switch, choice, slider, radio, swatches, buttons) and `U5Dialog` (one form
dialog: asks, confirms, risk, rename, server, loader, export, New instance, Fast mods, viewer). `shell.slint` gained the import, the
two page placements in the content area, `U5Dialog` and `U5Toast`; `shell.rs` gained `go`, one line in `navigated`, one in `run`;
`kit.slint`'s `Segmented` got padding around its labels.

## Ledger

`python tools/rust_ledger/mark_u5.py` sets the rows (kept as the record). Of the 120 U5 rows: **110 done** with a test, **1 n/a**
(`lazy.js`, code splitting has no meaning in a native binary), **9 `todo` with the missing piece named**:

| Row | Missing |
|---|---|
| `component/pages/instance/worlds.js`, `worlds_tools.js` | Copy to / Move to open the Transfer sheet (components/transfer_sheet.js, U6); drag-onto-instance shelf needs OS drag events |
| `component/pages/instance/mods.js`, `bridge_call/.../mods:switch_mod_version` | "Change version" opens discover/versions.js (U6) |
| `component/pages/instance/appearance.js`, `bridge_call/.../appearance:import_preset`, `:set_look_background` | import a look file and choose a wallpaper need the native file dialog |
| `component/pages/instance/screenshots.js`, `bridge_call/.../screenshots:set_background` | viewer zoom/pan, Copy image, Use as background |

So `cargo xtask uiledger check --upto U5` fails on exactly these nine rows (same state U3 left its layout rows in).

## RSS

The release app was not run in this session (the whole-workspace release build takes too long here); numbers come from the headless
software renderer inside the test process (`cargo test -p vx-ui --test u5_pages -- --nocapture`, debug build, 1100x800), as U3's did:

| State | RSS |
|---|---|
| test process, window shown, before any page | 46.7 MB |
| Instances page, 200 instances (cards are built for all of them) | 78.7 MB |
| Instance page, Content tab, 300 mods (window of ~25 rows) | 89.5 MB |
| after 60 scroll steps through the 300 mods | 89.5 MB (no growth) |
| after leaving the page (page state dropped) | 94.1 MB, and still 94.1 MB after 40 more visits of the 300-mod page (the allocator keeps pages; no growth) |

The 300-mod page costs about 11 MB more than the Instances page (the delta between the second and third rows): only the rows near the view exist as Slint elements
(`mod-rows` is a window of at most ~25), pictures are 64x64 RGBA in a 256-entry LRU, the page's own state is dropped on leave. Added to
U3's measured release Home (115.5 MB solid) that is roughly 125-130 MB, well inside the 180 MB budget; this is an extrapolation, to be
confirmed by U9's RAM gate on the release build. The Instances grid builds a card per instance (not windowed): fine for tens, 200 costs
~30 MB in the test, which is why the filter and the list view exist. Window it in U9 if real libraries are that large.

## Things the next phases must know

- **Pictures served over HTTP do not exist in the native window** (`/modicon/`, `/shots/`, project pictures): there is no UI server.
  Mod icons are read from the jar with `vx_content::mods::icons::jar_icon` (the same reader as the backend's) and decoded at 64 px;
  screenshots are read from `instances/<id>/minecraft/screenshots/<name>` and decoded at 480 px; both go through `u5/pics.rs`, which
  only accepts a plain instance id and a path without `..`. U6 will want the same for project pictures (the backend's cached endpoint
  has no native client yet).
- **`game`, `health` and `console` events** are subscribed in `pages_u5::events` (they keep `store.games` / `store.health` current);
  nothing else did before. Idempotent, so U4/U7 may subscribe too.
- **U6 registers the import flows**: `pages_u5::IMPORT.set(fn(ImportKind))`; until then the Import menu only names the items.
- Shared bits I wrote because the instance page calls them: severity words and the fix/undo flow (`u5/health.rs`), instance and world
  removal wording (`u5/removal.rs`), risk dialog (`u5/settings.rs`), safe-mode confirmation. U6/U7/U8 can reuse and mark their own
  rows (`components/health.js`, `safemode.js`, `removal.js`, `risk.js` are not marked here).
- The tab is not written into the URL on a tab change (router has no `replace`); a reload of the page returns to Overview.
- Dates: the zone offset comes from `localtime_r` on Unix and is 0 elsewhere (`pics::local_offset`).

## Review gate (run by hand)

1. Ledger rows have code and a test: every `test` names a test that exists and runs (`cargo test -p vx-ui u5::` and `--test u5_pages`).
2. Bridge names and argument order: each call builder is tested against the JS source (`js_calls`) and its argument vector.
3. i18n keys, copy, shortcuts, states: `u5::tests::every_key_used_by_u5_exists` scans every `t("...")` of `u5/` and `pages_u5/`; empty,
   loading and error states are in the models.
4. Consent, redaction, external links: `confirm_required` -> risk dialog -> second call with `true`; launch blocked -> launch-anyway
   dialog; delete asks with size and trash/permanent; names and MOTDs are text; no token is rendered.
5. Settings and appearance files readable by the previous build: nothing new is stored (`ui.presets`, `ui.instance_presets`,
   `instances_sort`, `instances_view` only).
6. Error messages: the backend's message goes to a toast or under the field unchanged.
7. No backend crate and nothing under `vortexmc/ui` changed (`git diff --stat main -- crates/vx-game ... vortexmc/ui` is empty).
8. No test dropped (no test of the JS side existed for these pages beyond the Python UI tests, which are U9's `test` rows).
9. RAM numbers above; release number pending.
10. One extra tree followed (merged into `vortexmc-native-ui-port-840932`).

Defects found by the review and fixed: the `Segmented` options had no padding; badges and actions in a list row were not centred;
the plate's status chip stretched; first ordering of `Show`/`Fetch` types missing `Clone`. None open.
