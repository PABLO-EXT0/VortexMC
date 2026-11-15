# U8 notes: Horizon

Headless flows in `crates/vx-ui/src/pages/hz/*` (one module per JS module, tests ported from the JS behaviour and the
`mock_horizon*.js` fixtures), the UI-thread glue in `crates/vx-ui/src/u6host/u8host.rs` (Horizon on the U6 page machinery:
`Snap`, worker-thread flows, the `Ui` seam for dialogs and toasts). Drawing reuses `ui/u6.slint`.

## What is in

| JS | Rust (`pages/hz/`) | Tests |
|---|---|---|
| pages/horizon.js, components/horizon.js | `runtime` (setup track, plate buttons, update/prepare/remove, installed builds, what Horizon supports) | unit |
| pages/horizon/gate.js | `gate` (flag off, unconfigured, expired, no licence, signed out: own words, one action each) | unit |
| pages/horizon/server.js | `server` (setup form, EULA never pre-ticked, start/stop, log poll 4 s, console command) | unit |
| pages/horizon_project.js | `project` (registry project, install, the prepare note, one install at a time) | unit |
| pages/discover/horizon.js | `discover` (registry search with the five arguments in order, kinds, sort, category, cards, 180 ms debounce, stale answers ignored) | unit |
| pages/instance/horizon.js, horizon_convert.js, components/channel.js | `channel` (builds, update, auto-update, mods folder, convert to the other channel) | unit |
| pages/instance/horizon_trust.js | `trust` (the dialog block for block, `Token`, `confirm`) | unit, form test |
| pages/instance/horizon_prepare.js | `prepare` (status, profile, every build button and its exact options, `start`, `build`, cancel, base check, keep a group, prerequisites) | unit |
| pages/instance/horizon_mods.js, horizon_row.js | `mods` (sections, rows, details, toggle, delete with Undo, add file/folder/dropped) | unit |
| pages/instance/horizon_sets.js, horizon_updates.js, horizon_pack.js, horizon_config.js | `sets`, `updates`, `pack`, `config` | unit |

## The consent path (what a native build needs)

`prepare::start` = `horizon_native_review(id, options)` -> `trust::confirm` -> `horizon_native_build(id, token, options)`.
`trust::Token` has a private constructor: `confirm` is the only function that makes one, and only after the player pressed the
build button **with the box ticked** (`Block::Check{required: true}`: the real dialog keeps the button asleep until it is ticked,
the box is never on by default, and a reply without the tick is not consent) and the backend accepted
`horizon_native_confirm(review_id, fingerprint, true)`. `prepare::build` takes a `&Token`, so no code path starts a build
without it. Tests: `trust::tests::*` (order and wording of every block, the button asleep until ticked, the data sent, no call
without a tick), `prepare::tests::without_a_tick_there_is_no_token_and_no_build`, and the options of each button
(`each_build_button_asks_for_exactly_its_options`: newest, base, pin, isolate).

## Where things live in the window

- `#/horizon` (Runtime and Dedicated server tabs), `#/horizon-project?instance=&id=`, Discover for a Horizon instance (was a
  redirect in U6) are U6-style pages.
- **A Horizon instance's channel card and Mods tab** (build panel, trust gate, updates, mods, sets, configs) are the page
  `#/horizon?instance=ID`: the instance page's Mods tab opens it (`pages_u5::open_tab`). One page instead of two tabs of the
  instance page; Decisions.md has the reason.
- Dialogs: `pages::port::Block` gained `Check`, `Mono`, `Input` and `Area`, `Reply` gained `checks` and `inputs`, `Button` can
  be asleep; `u6.slint` draws them, wraps long text and scrolls a long dialog; Enter in a one-line input confirms.

## Ledger

`python tools/rust_ledger/mark_u8.py` sets the rows (kept as the record): 89 rows, the 15 component rows, 54 bridge calls, the
11 dialogs, the Enter shortcut, the 2 pages and 2 routes, plus the four U6 rows that waited for `pages/discover/horizon.js`.
**3 component rows are `disputed` with the missing piece named**: `pages/horizon/gate.js` (the action opens the Accounts page, not
the sign-in dialog), `pages/instance/horizon_mods.js` (dropping files needs OS drop events; Add file does the same),
`pages/instance/horizon_prepare.js` ('Copy command' shows the command; there is no clipboard call).

## Tests and RSS

`cargo test -p vx-ui pages::hz` (71 tests: flows against scripted answers shaped like `mock_horizon.js`, i.e. the fakehorizon
fixtures; the backend side of the same flows is `crates/vx-shell/tests/horizon*.rs` against the real fake server and is unchanged),
`cargo test -p vx-ui --test u8` (the runtime page, a Native instance page with 300 mods, and the trust dialog drawn headless; PNGs in
`target/tmp/u8/`). RSS in the test process (debug, software renderer, 1100x800): 63.6 MB before, 97.7 MB after drawing the pages and the
dialog (+34 MB; the 300-mod page is windowed to under 30 elements). The release app was not run for U8.

## Things to know

- Shared test helper: `FakeApi::set` replaces the scripted answers of a method (`on`/`ok` queue them; the last repeats).
- Backend errors from `horizon_native_confirm` are shown as a toast; the JS wrote the message on the dialog's button.
- A Horizon changelog is shown as plain text (bold marks and bullets turned into text), not rendered markdown.
