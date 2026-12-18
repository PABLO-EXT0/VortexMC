# fix-u4: Discover page audit (read-only)

Worktree: /mnt/storage/VortexMC/GITCLONE/VortexMC/.claude/worktrees/night-u4 (HEAD 17a12b33, WIP commit)
Page origin: DiscoverPage sits at abs (87, 146) (app.slint: wrapper y 86, page x 87 y 60). Panel-local (filter panel x -1, y -3) = abs (86, 143).
Mockup reference: /mnt/storage/VortexMC/VortexMC-UI-Final/Linux/09-Discover.png (and 11, 13, 16 checked). Absolute px at 1920x1080.
Canonical right edge 1478 is used by the code; mockup panels end at 1514 (mockup's own mistake, per mockup-audit.md). Not listed as a fix.

## (a) Compile errors

1. crates/vx-ui-slint/ui/pages/discover.slint:2-6. Imports "pages/discover/*.slint" are resolved relative to ui/pages/, so they point at ui/pages/pages/discover/. Fix: change to "discover/style.slint", "discover/filter_panel.slint", "discover/results_panel.slint", "discover/filter_menu.slint", "discover/model.slint". (app.slint works because it lives in ui/.) Confidence high.
2. crates/vx-ui-discover/src/bridge.rs:6 and :93. `advance_page` is imported via `crate::{advance_page, ...}` and also defined locally as `pub fn advance_page`. That is E0255. Fix: remove `advance_page` from the line-6 import. Confidence high.
3. crates/vx-ui-core/src/lib.rs:66-68 (NOT a page file; foundation run). `upgrade_in_event_loop` takes `f: impl FnOnce(T) + 'static`, but its closure is passed to `slint::invoke_from_event_loop`, which requires Send. Every discover call site runs it from a worker thread, so this is E0277. Fix: `f: impl FnOnce(T) + Send + 'static`. This is a blocker outside the page's files; report it to the manager.
4. crates/vx-ui-discover/src/lib.rs:86-88 (test). `parse_categories` always inserts "All categories" at index 0, so the test expecting `vec!["Magic"]` fails. Fix: expect `vec!["All categories", "Magic"]`.
5. crates/vx-ui-discover/src/bridge.rs:6 `append_page` is imported and never used (warning). crates/vx-ui-discover/src/fixtures.rs:1 `DiscoverViewModel` is imported and never used (warning). Remove both. Check whether CI uses -D warnings.
6. crates/vx-ui-slint/ui/pages/discover/results_panel.slint:9 and discover.slint (`state: root.result-state;`). Property named `state` is risky in Slint. Rename to `result-state` on both sides. Medium-low confidence it is a keyword; the rename is cheap.
7. Unverified Slint syntax (check the Slint 1.19 grammar; no compiler here):
   - `int * length` and `int / int` used in: filter_menu.slint:13, 17; filter_panel.slint:67 (`38px + i * 221px`); results_panel.slint:27, 59 (`(i % 3) * 458px`, `floor(i / 3) * 108px`, `((root.results.length + 2) / 3) * 108px`); result_card.slint:31 (`floor(root.index / 3)`); discover.slint anchor-x. If rejected, write `1px * i` or `(i * 1px)`.
   - results_panel.slint:26 `for i in 15:` (integer range in for). If unsupported, use a model array.
   - focus ids named `focus` (filter_panel.slint:16, 32, 33, 81, 82; the names are fine but rename to `focus-ring` to avoid clashing with the builtin focus()).
8. Cargo.lock: has no `vx-ui-discover` entry (grep finds none). `cargo --locked` or CI with --locked fails. Needs a lock regeneration by the manager (not a page file). Note the crate depends on chrono 0.4, which is already locked.
9. Root Cargo.toml:3 `members = ["crates/*", "crates/vx-ui-discover"]`. The explicit line duplicates the glob. Revert to `["crates/*"]` to avoid the shared edit; the crate is already a member.

## (b) Missing features or states (brief)

10. No controller. Nothing connects DiscoverPage's in/out properties and callbacks to DiscoverViewModel or the bridge. Missing: attach(ui, bridge) that (a) sets instances, instance-ids, horizon-instances, versions and categories; (b) converts ResultItem to the Slint DiscoverResult struct (horizon, updated = relative_updated, installed, compatible, can-install, icon, category); (c) wires search-request, filter-changed, instance-selected, install-request, load-more-request and retry-request to spawn_search/spawn_install/spawn_next_page; (d) pushes install-error-message, installing-id and result-state back to the UI. app.slint:19 creates DiscoverPage with no bindings. Design note: a controller in vx-ui-discover cannot name the generated DiscoverPage type unless vx-ui-discover depends on vx-ui-slint, which would be circular. Put the attach fn in vx-ui-slint (pages/discover) or make it generic over a trait.
11. Result-state fixtures. fixtures.rs has no way to produce the error, no-horizon and loading states, because fixture_data returns only SearchResults. Add fixture_state(name) -> (ResultState, SearchResults), and add "no-horizon" to screenshot_states() (the view model's NoHorizonInstance state has no fixture).
12. Load more. results_panel.slint:66 calls load-more-request on every content-y change near the bottom, with no in-flight guard, no has_more check and no "loading more" row. Add a loading-more property, a has_more check in the controller, and a one-line footer state.
13. Escape closes menus only if the root FocusScope (discover.slint, the `FocusScope { ... key-pressed ... }`) has focus. It is focus-on-click:false and never focused, so Escape never arrives. Fix: call focus on the scope when a menu opens (or use forward-focus on the page).
14. Click-outside to close is partial. The full-page TouchArea (discover.slint, first TouchArea) sits under the panels, so clicks on the panels and results do not close an open menu. The left 35px strip TouchArea only covers x 0..35. Fix: put one TouchArea above the panels, under the menu, while a menu is open.
15. Result card hover state is missing (brief asks for hover). Add a subtle background on DiscoverResultCard (e.g. #FFFFFF08 rounded 12px) on area.has-hover.
16. Default screenshot state: mockup 09 shows Install-to "Better Adventures" and "Compatible with Better Adventures". The code default instance-name "" shows "Choose instance". Fixture "default" should set instance-name "Better Adventures" (mockup-audit says Home selects Northstar; decide, low).
17. Error and retry: results_panel error state exists; install error banner exists at fixed y 830 (over results). Add a dismiss action or auto-clear on next install. Low.

## (c) Layout vs mockup 09 (Linux, abs px)

18. filter_panel.slint:66-74. Control x/width. Mockup filter controls (abs x, width, y 278, h 48): Content 124 w223; Loader 364 w176; Minecraft 558 w168; Category 744 w259; Source 1021 w201; Sort by 1239 w237. Code: all width 204, x = 38+221*i (panel-local). Panel-local (abs-86) x: 38, 278, 472, 658, 935, 1153; widths 223, 176, 168, 259, 201, 237. y 135 (abs 278); height 48 (code 49). Labels (y 109, abs 252): x 39, 279, 472, 658, 935, 1153 (code uses 38+221*i). Mockup widths are content-sized; the mockup is the spec, so match it unless the owner decides otherwise. Pick and record in NIGHT-REPORT.
19. discover.slint anchor-x for menus. Must equal the control's panel-local x minus 1 (page-local, page abs 87): content 37, loader 277, minecraft 471, category 657, source 934, sort 1152. Code uses 37, 258, 479, 700, 921, 1142 (uniform pitch model). Menu width: code fixed 204; must be control width (loader 176, category 259). Mockup menu tops: abs 332 = page-local 186 (code 187, within 1px). Menu item pitch 47 and max-height 390 match.
20. filter_menu.slint:13 width comes from menu-width. discover.slint sets 204px for all menus; pass each control's width (see 19).
21. filter_panel.slint:64. Install-to control: mockup abs 1141..1476 (w 335), y 179..227. Code w 291 (abs 1141..1432). Mockup-audit suggests edge 1432 or 1410. Decide. Menu width (discover.slint:menu-width) follows the control.
22. filter_panel.slint:85 "Compatible with ..." text: mockup right edge abs 1476 = panel-local 1390. Code x 825 w 521 gives right edge 1346 (abs 1432). Fix: x 869 (right edge 1390, right-aligned text).
23. filter_panel.slint:84 "Show incompatible results": mockup text x abs 189 = panel-local 103; code 101. Set x 103 (2px). Minor.
24. result_card.slint:16-18 icon: mockup icon 52px at card-local x 6, y 21 (abs 118..170, 468..520). Code 54px at x 5. Set 52px at x 6 (minor).
25. result_card.slint:22-24 text x: mockup title and sub lines at abs 187, i.e. card-local 75. Code 73. Set x 75 (width 233 to keep the right edge).
26. result_card.slint:31 row separator: mockup line at abs y 548 (card-local 101) spanning x 112..533, so card-local 0..421. Code y 102, width 438. Set y 101 and width 421. Column dividers (results_panel.slint:21-22 at panel x 471 and 929) match the mockup (abs 557 and 1015).
27. Grid rows: pitch 108 (mockup titles at 471, 579, 687, 795, 903) and first card top abs 447 match code. Column pitch 458 (cards at Flickable x 0, 458, 916; abs 118, 576, 1034 for icons) matches. No change.
28. Install button: mockup abs x 428..532 (card-local 316..420), y 472..516 (card-local 25..69). Code x 316 w 105 h 44 y 25. Matches (w 104 in mockup). OK.
29. Scrollbar thumb: code at panel x parent.width-13 (abs 1465..1470). Mockup thumb abs ~1497..1502 relative to its own 1514 edge, i.e. 15px from the edge. With the canonical 1478 edge, 13px from the edge is the matching value. Keep. Thumb height 90 matches mockup thumb ~90. Thumb is static (not synced to Flickable): see item 30.
30. results_panel.slint:69-72. The scrollbar thumb is drawn at a fixed y 0 and does not track the Flickable. Its comment calls it a deliberate affordance. Bind y to the Flickable viewport ratio, or remove it and let Flickable show its own indicator.
31. Mockup 13 and 11 menus, checked: Category menu abs x 744 w 259 y 332..722 (h 390); Loader menu abs x 364 w 176 y 332..582. Menu rows: checkmark at abs x 975 (Category) and 512 (Loader), i.e. menu-local ~231 and ~148. Code checkmark: parent.width-34 with width 22. For the 176 menu it must be parent.width-34-? Recompute after 19-20 (check: 176-34=142 which is about 148; mockup check spacing ~ right inset 30).

## (d) Size caps
- .rs: largest model.rs 279 lines (cap 800). OK.
- .slint: largest discover.slint 121 (cap 500). OK.
- Crate total (vx-ui-discover/src): 934 lines (cap 4000). OK.
- Note: discover.slint comment says the thumb is a "deliberate affordance". Fine.

## Other checks passed (read-only)
- Bridge method names exist in docs/rust-rewrite/ledger/api.json and the crates (list_instances, list_versions, list_content_categories, search_content, horizon_registry_search, horizon_registry_install, list_content_versions, plan_content_install, install_content, list_installed_content).
- Bridge::spawn / call signatures match the calls in bridge.rs. ApiError fields match (code, message, details). Slint 1.19.1 is locked.
- Unit tests exist for filters, search params, horizon routing, paging, install marks, compatibility, and formatting (lib.rs tests).
- Tokens.accent, with-alpha and brighter exist in ui/tokens.slint. Imports "../tokens.slint" from pages/ and pages/discover/ are correct.

## Count
- compile: 9 items (2 high-confidence errors in the page: 1, 2; 1 blocker outside the page: 3; 4 test failure; 5 warnings; 6-7 syntax checks; 8 Cargo.lock; 9 root Cargo.toml).
- missing: 8 items (10-17).
- layout: 13 items (18-31 minus the non-issues).
- size: 0 items.
