# U9 notes: visual regression, interaction, accessibility, RAM gates

Everything is in `crates/vx-ui/tests/u9.rs` (one `cargo test -p vx-ui --test u9`, about 70 s), `cargo xtask uiram`
(`crates/xtask/src/uiram.rs`), and the ledger rows set by `tools/rust_ledger/mark_u9.py`.

## (a) Visual regression: `u9::the_shell_renders_everywhere_...`

One headless window renders the shell (rail, sidebar, bars, status line) for **5 layouts x 6 themes x 9 pages x English**, plus the
**pseudo-locale** on Home for every layout x theme (270 + 30 renders; the pseudo-locale only has to change something where the layout
shows words: an icon-only rail such as XMCL's has none). Each render is compared with **every golden screenshot there is** for that
layout x theme x page (`docs/native-ui/golden`, 1100x800): the most frequent colour of the rail, the bar and the status line
(the mean for translucent glass) within 14/255 per channel (glass 40). Result: **all compared regions within tolerance**; the
report with every difference is `target/native-ui-u9/matrix-report.json`. Only `en` exists as a locale (U0 noted it), so there is no
second-locale golden; the pseudo-locale stands in for text length.

Not compared, on purpose: page bodies (each phase tested its pages against its fixtures and goldens-by-region; a body diff of text
would measure font hinting), the title bar (frameless only), overlays.

## (b) Interactions

- `golden/interactions.json` (U0's recording: per page, the dialogs and bridge calls it makes) holds 5 pages with open rows
  (`target/native-ui-u9/interaction-gaps.json`: accounts 2, home 2, horizon 1, instance 8, instances 2 rows still `todo`), and every
  recorded interaction has a ledger row (`the_recorded_interactions_have_ledger_rows_and_the_gaps_are_listed`).
- **Every `done`/`verified` row names a test that exists**: 1,626 references, resolved to a module, function, or integration test file
  (`every_done_or_verified_row_names_a_test_that_exists`); a row without a test, or naming a test that was renamed away, fails.
- **Nav clicks**: for every layout, clicking each rail/tab item navigates to the page the layout's own rail.js links to
  (`layouts::href_for`). This found a real bug: Crit's and Leather's items `addons`, `skins` and `servers` had no route of that name and
  did nothing when clicked; fixed (`layouts::href_for`: `addons` is Discover, `skins` is Skin, `home`/`play` is Home).

## (c) Keyboard and screen reader

- `clickable_elements_have_a_role_and_a_name`: a static lint of every `.slint` source: each element that handles a click must be, or
  sit inside, an element with an accessible role and name. 58 clickable areas, **0 findings** (the three kinds of pointer-only plumbing
  are exempt by pattern: window resize grips and the drag region, click-outside scrims that Esc also closes). The ratchet is 0.
- Tab-wrap, live-region and toast announcements are state machines tested in `overlay::tests` (U1); focus order and shortcuts are
  tested where each page was built (`kit::shortcuts`, the page tests).
- **Not tested here**: a real screen reader (Orca/NVDA/Narrator) on the running window, and keyboard-only operation of the whole app by a
  person. The accessibility tree exists (Slint `accessibility` feature, roles and names above); nobody has walked it with a reader.

## (d) RAM gates

| Gate | Where | Budget | Measured |
|---|---|---|---|
| idle Home, the real release binary | `cargo xtask uiram [--bin PATH] [--secs N] [--budget-mb 120]` | 120 MB whole process; no growth over the samples | U10 numbers in `U10-NOTES.md` |
| Instance page with 300 mods | `u5_pages` (asserts) | 180 MB whole app = backend ~95 MB + UI 85 MB: the UI share, measured from before the page, under 85 MB | 11 MB for the page, 43 MB for the window and pages |
| soak (pages and looks switched for a while) | `u9` soak, `VX_SOAK_SECS=1800` for 30 minutes | RSS after warm-up grows by under 24 MB | 90.1 MB after 40 renders, 90.1 MB after 106 (15 s default) |
| soak of the idle real process | `cargo xtask uiram --soak-minutes 30` | grows by under 10 MB | run by U10 |

`uiram` needs a display (the window opens) and Linux (/proc); it prints and passes elsewhere. The in-process soak cycles layouts, themes
and pages, which is what costs memory in this UI (textures, images, elements); the bridge and the backend are not in it. A 30-minute
run of the real app with a person-driven page tour is not automated: the app has no scripting hook, so that part is a manual
`cargo xtask uiram --soak-minutes 30` with the pages opened by hand, and has not been done.

## (e) The Python tests

`python tools/rust_ledger/mark_u9.py` maps all 69 rows (kept as the record): **53 done** (the Rust test that carries the behaviour
is named in the row), **11 n/a with a reason** (pytest fixtures, the webview bundle and static JS wiring, the Python release tool,
manual webview perf scripts), **5 `todo` that cannot be tested yet**:

| Row | Why |
|---|---|
| `test_alive_browser.py` | pointer effects (tilt, magnetic pull) are not ported (`motion/js/pointer`) |
| `test_critlayout_pages.py`, `test_prismlayout_pages.py`, `test_prismlayout_windows.py`, `test_xmcllayout_pages.py` | the layouts' page bodies are not built (Decisions.md 8) |

## Rows that could not be tested

Beyond those five: the 5 pages' open interaction rows above, the shortcuts and dialogs of the layouts' page bodies, and the whole
class "a person using the real window" (screen reader, 30-minute tour, DPI 150%, Windows). They are listed in `U10-NOTES.md`.
