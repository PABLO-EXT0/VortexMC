# Discover audit (shot 03-discover at 1920 and 1180; mockups 09–16, Linux set)

Method: viewed shots and mockups; pixel-scanned panel edges, divider extents and scroll track in 09 vs shot; zoomed crops for text insets. Positions are canvas px (±1px). Shot set contains only the **error state** (network blocked), so ready-state cards and open menus are judged from code against mockups 09–16, not from screenshots. Windows and Linux mockups differ only in the window-control glyphs (x 1740–1894, y 24–63), which is chrome, not this page. Logo left as-is per owner.

## Discover — shell and filter panel (shot 03, mockup 09)
- [P1] Filter panel is 1392px wide, so the Sort-by control ends flush with the panel's right edge (0px right inset vs 38px left inset). Mockup panel right edge is x≈1514; shot is x≈1477. The results panel has the same width problem — `pages/discover.slint:39` (`width: 1392px`) and `pages/discover.slint:52` (`width: 1392px`) — fix: both to `width: 1428px` (x stays -1px; filter row children already sit at the mockup's canvas x).
- [P2] Filter panel top is 6px high (shot y≈143, mockup y≈149). Bottom edge is right, so only the top is off — `pages/discover.slint:39` `y: -3px` → `y: 3px`. Then shift each child of the filter panel up 6px in panel-local y so the controls stay where they are: `pages/discover/filter_panel.slint` title line 65 `y: 38px` → `30px`; search field line 67 `y: 35px` → `29px`; Search button line 73 `y: 35px` → `29px`; "Install to" line 74 `y: 35px` → `29px`; instance control line 75 `y: 35px` → `29px`; labels lines 77–82 `y: 109px` → `100px`; filter controls lines 83–88 `y: 135px` → `129px`; toggle lines 91 `y: 213px` → `207px`; toggle label line 98 `y: 208px` → `202px`; status text line 99 `y: 208px` → `202px`.
- [P2] Instance selector is 291px wide; mockup is 335px (canvas x 1055 → 1390). `pages/discover/filter_panel.slint:75` `width: 291px` → `335px`. The instance popup must match: `pages/discover.slint:69` default branch `: 291px` → `: 335px`.
- [P2] Panel colour is warm brown (sampled rgb 36,33,29 from `#17140FE8`); mockup is cool charcoal (sampled 26,28,34). Shifts the whole page's tone. `pages/discover/style.slint:2` `panel: #17140FE8` → `#1A1C22EB`. (Results panel also uses `Style.panel`; mockup results sample is 18,21,22, so the same token works if you prefer `#16181DEB` for results only.)
- [P2] Filter control value text starts 13px from the control's left edge; mockup starts 20px in (“Mods” at x≈144 on a control at x≈124). `pages/discover/filter_panel.slint:39` `x: 13px; width: parent.width - 39px;` → `x: 20px; width: parent.width - 46px;`.
- [P3] Chevron sits 22px from the control's right edge (centre); mockup ≈26px. `pages/discover/filter_panel.slint:40` `x: parent.width - 31px` → `x: parent.width - 35px`.
- [P3] "Show incompatible results" is 16px; mockup text runs 189→399 (210px) against 189→388 (199px) in shot, i.e. 17px. `pages/discover/filter_panel.slint:98` `font-size: 16px` → `17px`.
- [P3] "Install to" label is 16px; mockup is ~67px wide vs 63px here, i.e. 17px. `pages/discover/filter_panel.slint:74` `font-size: 16px` → `17px`.
- [P3] Search field is 506px wide at x 279; mockup field spans x 280→784 (504px). `pages/discover/filter_panel.slint:67` `x: 279px; … width: 506px` → `x: 280px; … width: 504px`.
- [P3] Field labels "Content" and "Loader" sit 1px right of their controls (x 39 vs 38; 279 vs 278). `pages/discover/filter_panel.slint:77` `x`/`width` → `x: 38px`; `:78` → `x: 278px`.
- [P3] Right-hand status line ("Select an instance to see compatibility") is 15px. Mockup's "Compatible with Better Adventures" spans 281px; measure the rendered width at 15px and bump to 16px if shorter. `pages/discover/filter_panel.slint:99` `font-size: 15px`.

## Discover — results area, error state (shot 03 at 1920 and 1180)
- [P1] Column dividers at x 471 and 929 are drawn full-height (y 21→553) with no condition, so they show in error, empty, no-horizon and loading states over empty columns. In the 1920 shot they run from y≈431 to 983 with nothing between them. `pages/discover/results_panel.slint:22-23` → delete both; draw per-row segments inside the grid instead (see next-but-one finding).
- [P1] "Try again" is left-aligned at panel x 24 (screen x 110→221) while the message above is centred at x≈782, so the button looks detached. VerticalLayout does not centre fixed-width children. `pages/discover/results_panel.slint:45` → wrap: `HorizontalLayout { alignment: center; DiscoverButton { width: 112px; height: 40px; label: "Try again"; clicked => { root.retry-request(); } } }`.
- [P1] Same bug on the no-horizon CTA: "Create Horizon instance" (184px) sits at the left edge under centred text. `pages/discover/results_panel.slint:51` → same `HorizontalLayout { alignment: center; … }` wrap.
- [P2] Error block reads as unfinished: text and button float on a flat dark field with no icon. Add a warning mark above the title: `pages/discover/results_panel.slint:43` precede with `HorizontalLayout { alignment: center; Image { width: 28px; height: 28px; source: Icons.triangle-exclamation-point; colorize: #F0A29AFF; } }` (icon exists in `icons/icons.slint`).
- [P3] Try again is a ghost button while the no-horizon CTA is `accent: true`; the error state's primary action should match. `pages/discover/results_panel.slint:45` → add `accent: true`.
- [P2] Install-error banner overhangs the results panel: y 830 + 38 = 868, but the panel bottom is 285 + 575 = 860. It also collides with "Loading more…" (same y). `pages/discover.slint:77` `y: 830px` → `y: 806px` (16px clear of the panel bottom). Hide or relocate "Loading more…" (`pages/discover/results_panel.slint:81`) while the banner is up.
- [P2] Banner border `#A29A88F0` is beige-grey on a red fill, reads muddy. `pages/discover.slint:77` `border-color: #A29A88F0` → `#FD736F66`.
- [P2] Scroll track and thumb sit at `parent.width - 13px`; with the 1428 panel they land ~5px right of the mockup's track (x≈1496–1501, 13px from panel edge). `pages/discover/results_panel.slint:74` and `:76` → `x: parent.width - 18px`.

## Discover — results grid, ready state (code vs mockup 09/16; no ready-state shot exists)
- [P2] Dividers in the mockup are per-row segments, not one continuous rule: x 557 and 1015, y≈458→530 in row 1 (72px tall, 11px below each row top, row pitch 108), and they scroll with the grid. Replace with an in-card rule in `pages/discover/result_card.slint` after line 35: `if Math.mod(root.index, 3) < 2: Rectangle { x: 445px; y: 11px; width: 1px; height: 72px; background: #FFFFFF1A; }` (x 445 is the same offset from each card's left edge for columns 1 and 2, matching 471 and 929 in grid space).
- [P3] Loading skeleton doesn't match the final card geometry: icon 54px at x 5 (card 52px at x 6), title bar at x 73 (card title at x 75), author bar y 46 (card author y 39). `pages/discover/results_panel.slint:29-33` → icon `x: 6px; width: 52px; height: 52px`, text bars `x: 75px`.
- [P3] Card internals appear 1px off the mockup (icon x 6 vs ~5, text x 75 vs ~74, Install x 316 vs ~315). Confirm on a ready-state shot before changing. `pages/discover/result_card.slint:21`, `:26-28`, `:30-34`.
- [P3] "Loading more…" sits at y = parent.height − 30 inside the grid, over the last row's Install buttons. `pages/discover/results_panel.slint:81` → `y: parent.height - 26px` plus a backing pill, or move to the header of the list.

## Discover — dropdown menus (mockups 10–15)
- [P2] Content menu is capped at 300px but needs 7 × 47 + 12 = 341px, so "Horizon mods" is hidden behind a scroll with no hint (mockup 10 shows all seven). `pages/discover.slint:70` add `root.open-menu == "content" ? 341px :` before the 300px default.
- [P3] Content menu anchor-x is 37px; its control is at 38px. `pages/discover.slint:67` `37px` → `38px`.

## Discover — data and state
- [P2] Page opens with "Choose instance" and "Select an instance to see compatibility". Mockup 09 shows an instance selected ("Better Adventures"), so Install buttons never show in shots. Default `instance-name` / `instance-id` to the first instance in the Discover controller (Rust) — not a .slint change; `pages/discover/state.slint:29-30` are the defaults.
- [P3] Version list lacks "1.21.4", which mockup 16 (Horizon) shows selected. `pages/discover/state.slint:48` → `["1.21.4", "1.21.1", "1.21", "1.20.6", "1.20.1"]`.

## Files to change
- /home/user/VortexMC/crates/vx-ui-slint/ui/pages/discover.slint (lines 39, 52, 67, 69, 70, 77)
- /home/user/VortexMC/crates/vx-ui-slint/ui/pages/discover/filter_panel.slint (lines 39, 40, 65–99 y-shifts, 67, 74, 75, 98, 99)
- /home/user/VortexMC/crates/vx-ui-slint/ui/pages/discover/results_panel.slint (lines 22–23 delete, 29–33, 43, 45, 51, 74, 76, 81)
- /home/user/VortexMC/crates/vx-ui-slint/ui/pages/discover/result_card.slint (after line 35; optional ±1px at 21, 26–34)
- /home/user/VortexMC/crates/vx-ui-slint/ui/pages/discover/style.slint (line 2)
- /home/user/VortexMC/crates/vx-ui-slint/ui/pages/discover/state.slint (lines 29–30 defaults, 48 versions)
- Controller (Rust, Discover): default instance selection (not edited by this audit)

Counts: P1 4 · P2 11 · P3 12 (27 total)
