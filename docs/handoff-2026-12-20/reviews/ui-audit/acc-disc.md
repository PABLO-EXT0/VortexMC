# acc-disc report (round 3)

## Bugs from the task
1. "1 players" -> FIXED. accounts.slint header count now reads "1 player" (ternary on total-count == 1).
2. Accounts column edges -> NO CHANGE. Mockup 23/24 use the same geometry as the code on the 1920 canvas: left column 86-1230, Add a profile 1253-1755 (right margin 166 is in the mockup). The 72 / 1462 reading is the same layout at 1600 scale. Fixed instead: Other players card height was fixed at 535 px. Now 286 px for two rows (mockup 23), 66 + 110*rows, capped at 535 px (mockup 24). The list height follows the card.
3. Discover dead strip -> NO CHANGE. Mockup 09 also has the filter card and results panel at x 86-1514 (1428 wide), so the empty strip is in the mockup. Verified against mockup 09 within about 2 px: row 1 (title, search, Search, Install to), row 2 (six dropdowns and their x positions), toggle row, and vertical positions. Widening would depart from the mockup; this is an owner decision.

## Audit items fixed
- 04 accounts P2: Ely.by and remove confirm dialogs now close on a scrim click (TouchArea on the scrim, absorber on the card). Esc not added: it needs focus wiring I could not run.
- 04 accounts P2: 15px and 16px labels in accounts.slint, plus ProfileButton and "Delete folder", raised to 17px.
- 02 discover P2: "Create Horizon instance" button widened 184 -> 212 px (results_panel.slint:56). "Installing…" button widened to 124 px at x 297 so it ends at 421 (result_card.slint:31).

## Skipped
- Change skin on other-player rows: a product decision (mockup 23 shows it; code omits it). Not added.
- Empty-state "Add a profile" CTA and Esc-to-close for dialogs: new behaviour, not checkable without running the app.
- Discover banner width (02 P3): not in mockup; left.
- Accounts r1 note said the header braces were fixed. The file did not have them, so the header bug was still live.

## Deferred (outside my files)
- Discover default instance (audit 02 P2): preselect the first instance and its id in the Rust Discover controller on load, so Install shows. Change `DiscoverState.instance-name` / `instance-id` (discover/state.slint:7-8 defaults) from the shell side. Not a .slint change.

## Checks
- `slint-compiler ui/app.slint`: exit 0, no errors (info/warning lines only, none for my files).
- No Rust edits, so cargo was not run. No commit, no git commands.
