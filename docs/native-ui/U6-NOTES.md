# U6 notes: Discover, Modpacks, Packs, Trash, Import

Crate `crates/vx-ui`. Everything that decides something is plain Rust under `src/pages/`, tested headless against a scripted backend
(`pages::port::testkit`: `FakeApi` records method names and argument order, `FakeUi` scripts dialogs and records toasts, `FakeTasks`
finishes tasks). The Slint side is one data-driven host (`ui/u6.slint`, `src/u6view.rs`, `src/u6host.rs`).

## What is in

| Module | Ports | Notes |
|---|---|---|
| `pages::port` | the seams: `Api` (bridge), `Tasks` (waitTask), `Ui` (toast, ask, review, navigate, open_page) | flows block on a worker thread where the JS awaited |
| `pages::content` | contentcard.js, loaderpicker.js `drawBuilds` | tags, meta, ISO dates, build choice |
| `pages::discover` | discover.js, discover/filters.js, results.js, target.js | `search_content` request, tokens (stale answers dropped), saved tab/search/filters, chips, notices, action slot, target picker |
| `pages::install` | discover/install.js, versions.js | plan, confirm only when something must be decided, `warned` flag, data pack world picker, version rows and filters |
| `pages::review` | packreview.js | `ReviewForm`: the gate (`valid`/`confirm`), every row of the review |
| `pages::modpacks` | modpacks/flow.js | file, zip, site; the held archive is always discarded; gate checked again before `install_*` |
| `pages::import` | instances/importwizard.js, import_loader.js | wizard state machine, disk check live, loader section, done lines |
| `pages::packs` | packs.js, packs/{head,row,resource,shader}.js | `Packs` handle: undo toasts call back into it, reorder, presets, engine offer once, dropped files (128 MiB), bounded thumbnails |
| `pages::trash`, `pages::removal`, `pages::transfer` | trash/*.js, removal.js, transfer_sheet.js, transfer_view.js | typed deletion, world restore asks only when it must, make-room question, transfer plan/gate/undo |
| `pages::updates` | updates.js | toast once per version |
| `pages::dialogs` | the dialogs as data (`Form`) | `AskForm`, `ReviewDialog`, `WizardForm`, `TransferForm` |
| `pages::snap` | page view models (`Snap`) | what each page shows, no window needed |
| `imgcache` | "decoded at display size, bounded cache" | 8 MB LRU, 96 px, failures cost nothing |
| `u6view`, `u6host`, `ui/u6.slint` | drawing, routes, threads, toasts, dialogs, pictures, prefetch-on-hover | `Host::install` from `shell.rs`; `route_changed`, `open_import`, `open_transfer` are the entry points for other pages |

Ledger (phase U6): **108 done, 8 n/a, 7 disputed, 0 todo** (`cargo xtask uiledger report`). 95 new unit tests in `pages::*` and
`imgcache`, 1 view test (`tests/u6.rs`). Every i18n key the modules use is checked to exist (`pages::keys`).

## Security behaviour (rule 6)

- Unsafe archives: skipped files and bundled programs each need their own ticked box, the JVM arguments are applied only when ticked,
  a pack that does not say its Minecraft version needs one typed; the Install/Import button is asleep until all hold. The gate is
  in `ReviewForm::confirm`, in each dialog form, and again in `modpacks::gate_open` before `install_modpack` /
  `install_instance_import` (and `Wizard::options` before `install_source_import`). Tested: `unsafe_archives_need_every_confirmation`,
  `the_gate_is_checked_again_before_anything_is_sent`, `the_review_dialog_will_not_send_options_until_the_gate_is_open`.
- Risk copy is the JS copy (same i18n keys: `packreview.*`, `transfer.red_*`, `removal.*`, `import.*`).
- Deleting a world for good needs its name typed: `confirm_typed` compares the typed text itself, a stray "confirm" with the wrong word
  does nothing (`deleting_a_world_for_good_needs_its_name`). A transfer from a newer version needs "Transfer anyway" (`Transfer::ready`).
- External pages go through `open_content_page`, then the confirmation the backend asks for (`kit::dialog::external_plan`).
- Every string on a card, pack or archive is drawn as plain `Text`; nothing is parsed as markup. No token is read, shown or logged.

## RSS

Measured in the headless view test (debug build, software renderer, 1100x800, numbers are deltas inside the test process):

| | RSS |
|---|---|
| shell drawn, no page | RSS_BEFORE kB |
| Discover with 5000 results, scrolled to the middle, 8 MB of pictures cached | RSS_DISCOVER kB |
| then Packs (3000 rows), Trash and a dialog | RSS_ALL kB |

The lists are windowed: 12 card elements for 5000 results, under 30 row elements for 3000 rows; the picture cache is capped at 8 MB
(`imgcache::DEFAULT_BUDGET`, asserted) and emptied when the page is left. The whole-process release number (`vortexmc --native`, Discover
open) was **not measured**: it needs the real backend and a display session.

## Gaps and things the next phases should know

- **Look**: `page/discover`, `page/packs`, `page/trash` are `disputed` (Decisions.md, U6 entry 3). Not built: drag handles and drag and
  drop reorder of packs, the "..." menu on a card (two icon buttons instead), filters side column, the Crit/Prism/XMCL page bodies.
- **File drop on the window** is not forwarded: `Host::drop_files` exists and is tested through `Packs::take_files`, the winit drop event is
  not hooked (U9/U2 own the dropzone surface).
- **Entry points for other pages**: Instances "Import" must call `u6host::open_import(None)`; the Worlds tab's Transfer must call
  `Host::open_transfer`; instance removal and world removal flows are `pages::removal::{remove_instance, remove_world, remove_worlds}` (pure
  functions over `Api`/`Ui`): U5 wires them.
- **Horizon**: `discover/horizon.js` and its three calls are `disputed` (U8). The shader tab's "update" for a Horizon instance shows the
  update button but the preview dialog (`previewUpdates`) is U8; it currently does nothing for Horizon.
- Time zone offset is 0 in relative dates (Decisions.md entry 9).
- `provenanceBadge` (instance/mods_row.js, U5) is re-implemented privately in `pages::packs::provenance`; dedupe when U5 lands.
- `sound` cues for toasts are the U2 cues (`ToastView` runs `Sfx.cue`); the Packs/Trash toasts here use `ToastView`.
- `Alt+Up/Down` needs keyboard focus on the row: rows are not in the tab order yet (U9 keyboard pass).

## Review gate (run by this session, Opus checklist)

1. Every phase row has code and a test: `cargo xtask uiledger check --upto U6` lists only rows of earlier/later phases, and the four
   disputed Horizon rows; `done` rows without a test: none.
2. Bridge method names and argument order: each flow test asserts the exact `Vec<Value>` the JS sent (`one_click_stays_one_click`,
   `versions_load_with_exact_arguments`, `the_gate_is_checked_again...`, `running_a_transfer_sends_the_exact_options...`, ...); a script
   comparing every `api.<name>(` in the ported JS files to the Rust call names found none missing.
3. i18n keys, copy and states: `pages::keys::every_key_used_exists`; copy is built from the same keys with the same variables.
4. Consent, redaction, external links: see Security behaviour.
5. Settings and appearance files: untouched (the only persisted thing U6 writes is the Discover session via the existing `session`).
6. Error messages: the backend's `message` is shown unchanged (toast or banner); codes `trash_conflict`, `world_trash_no_instance`,
   `world_conflict`, `confirm_required`, `offline`/`network` keep their branches.
7. No backend crate and nothing under `vortexmc/ui` changed. Outside `vx-ui`: one closure in `vx-shell/src/native.rs` (`NativeHost.icons`).
8. No test dropped (the Python/JS UI tests are the U9 `test` rows).
9. RAM: see the table; within budget in the test process, whole-process number not taken.
10. One-extra-tree: followed (merge into the shared tree, verified, tree and branch removed only after the check).
