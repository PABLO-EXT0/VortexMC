# Audit 02: Discover + Skin (round 2)

Scope: Discover (shot 03-discover) and Skin (shot 05-skin), at 1920x1080 and 1180x760 in /home/user/shots/r3-1920 and r3-1180. Mockups: /home/user/mockups/Linux/09-Discover.png, 20-Skin-Catalog.png, 21-Skin-My-Skins.png, 22-Skin-Capes.png. Code: /home/user/VortexMC/crates/vx-ui-slint/ui/pages/discover*, pages/skin*. Read-only; nothing edited, no cargo, no app run.

Shot coverage: both pages are shot only in their error state (network blocked). Ready-state cards, open menus, the capes view, the "My Skins" grid (only the tab label is visible) and the preview with a skin loaded are judged from code against the mockups, not from pixels. Canvas coordinates are used below; screen = canvas + page offset (Discover filter panel x 86, Skin preview x 87).

## Round-1 status

Discover, r1 P1/P2:
- Fixed: filter panel width 1428 and top y 3; instance control 335; panel colour #1A1C22EB; control text inset 20; column dividers removed from results and redrawn per card; Try again and no-horizon CTA centred; error icon added; Try again accent; install banner y 806 and border; scroll track x -18; loading skeleton geometry; content menu height 341; versions include 1.21.4.
- Not fixed: default instance selection (state.slint:7-8 still empty, shot shows "Choose instance", so Install never shows in a shot); loading-more pill (see P3 below).
- Regression from r1: content menu anchor (see D1).

Skin, r1 P1/P2:
- Fixed: tab label and underline alignment (tab.slint:22 now `x: 0px; width: parent.width`; shot confirms); preview arrows symmetric (x 50 / 235; shot confirms 20px each side); preview column centre at canvas 160 (shot confirms); placeholder height 292; error block centred and Retry as a real button; Critical underline 65px; category menu painted above cards with a scrim; heart y 152; drawn heart Path; card title and heart geometry; card Apply 40px; dead ternary removed.
- Not fixed: sticky focus ring (P1 S1 below); source tabs not right-aligned (S3); empty-state figure still crude (S4); load-more width (S10); error copy still duplicated (S8).

## Discover

- [P2] Content menu opens 1px right of its control (control is at canvas x 37 = panel x -1 + 38; menu anchored at 38). This is an r1 regression: r1 changed 37 to 38 using panel-local x. Other anchors already use canvas x (loader 277, minecraft 471, instance 1054). — `pages/discover.slint:67` — fix: `root.open-menu == "content" ? 37px` (was 38px).
- [P2] Column divider drawn after the last card even when the cell to its right is empty (e.g. 1 or 2 results, or the last row). Shows a dangling rule over empty space. — `pages/discover/result_card.slint:37` — fix: `if Math.mod(root.index, 3) < 2 && root.index + 1 < root.result-count: Rectangle { x: 445px; y: 11px; width: 1px; height: 72px; background: #FFFFFF1A; }`.
- [P2] "Installing…" label (icon 16 + 6 spacing + ~92px text at 17px/600) is wider than the 105px DiscoverButton, so it will clip or overflow. Not visible in any shot; likely from measurement. — `pages/discover/result_card.slint:31` — fix: `width: 124px` for the Installing button only (keep x 316 → ends 440, still inside the 458 card; or move x to 297 so the right edge stays at 421).
- [P2] "Create Horizon instance" (17px/600, ~200px text) is in a 184px button, so it clips. The label is not in any shot. — `pages/discover/results_panel.slint:51` — fix: `width: 212px` on that DiscoverButton.
- [P2] Default instance is empty on open: the page reads "Choose instance" and "Select an instance to see compatibility", so no Install button can show in shots and mockup 09 ("Better Adventures") is never matched. — `pages/discover/state.slint:7-8` (defaults) — fix: Rust Discover controller should preselect the first instance and its id (not a .slint change).
- [P3] "Loading more…" pill sits at panel y height-34, floating over the bottom of the card grid, so it covers card text while scrolling. — `pages/discover/results_panel.slint:82` — fix: `y: parent.height - 30px` plus a 1px `#FFFFFF14` border on the pill, or move it to the top edge of the grid (y 22).
- [P3] Scroll track and thumb span y 30 to height-30, but the grid viewport is y 16 to 557, so the track starts 14px below the first row and ends 18px short of the last. — `pages/discover/results_panel.slint:74` and `:76` (track/thumb `y: 30px`, `height: parent.height - 60px`) — fix: track `y: 16px; height: parent.height - 34px;` and the thumb's `30px` to `16px` in its y expression.
- [P3] Install-error banner is 720px wide at x 26 and does not span the 1376px grid (grid runs x 26 to 1402), so it reads as an orphan toast. — `pages/discover.slint:77` — fix: `width: 1376px;`, and set the message `Text` `width: parent.width - 56px` (unchanged).
- [P3] Filter panel padding is uneven: left and right inset 38px, top 29px (search row y 29), bottom about 23px under the status line. Mockup has the same, so this is a judgement call; tighten the top inset to 34px if you want the panel to read as balanced. — `pages/discover/filter_panel.slint:65-99` — fix: leave as is unless you want it tighter; if you do, move the top row to y 34 and reduce the panel height from 256 to 251 so the bottom gap stays.
- [P3] Placeholder "Search projects" and typed text are 18px while every control value is 17px and the Search button is 17px. — `pages/discover/filter_panel.slint:68-69` — fix: `font-size: 17px` on both (keeps the field as one size with the controls).
- [P3] Right status line is 16px ("Compatible with…") while the toggle label beside it is 17px; they sit on the same row. — `pages/discover/filter_panel.slint:99` — fix: `font-size: 17px` if the status still fits in 521px at 17px; otherwise keep 16px and treat as deliberate.

Discover: no P1 found in the error state. All visible geometry (panel edges, dividers, banner, centred CTA) checks out against mockup 09 within 1px.

## Skin

- [P1] Sticky focus ring after mouse click (still open from r1). The r1 fix removed `root.focused = true`, but each FocusScope still takes keyboard focus on click (Slint's default `focus-on-click` is true; the Discover file sets it to false on every control). Result: Choose PNG, Classic, Slim, Apply, Reset and every card Apply keep a 2px accent ring after one click; the card heart and the arrows do the same. — `pages/skin/button.slint:24` (FocusScope; border uses it at lines 21-22), `pages/skin/tab.slint:13` (its underline and colour use `focus-scope.has-focus` at lines 23 and 26), `pages/skin/arrow.slint:10` (border at line 20), `pages/skin/skin-card.slint:64` (heart-focus border at line 74) — fix: add `focus-on-click: false;` to each of those four FocusScopes. Keyboard Tab focus still works.
- [P1] First cape looks wrong: `cape-key` is `index >= 1 && index <= 6 ? index : 0`, so card 0 ("Ember") gets key 0 (default slate fill, generic ring emblem, accent tone) instead of its flame in #FF8057. Cards 1-5 are correct. Capes past the sixth (after load more) also fall back to the default look. — `pages/skin/skin-card.slint:17` — fix: `property<int> cape-key: Math.mod(root.index, 6) + 1;` (the `cape-key == 0` branches in lines 18-37 and 55 become unreachable and can be removed).
- [P2] Source tabs (LabyMod / Critical) are not right-aligned to the grid. Shot: Critical text ends at screen x 1333, grid and Load more end at 1380 (canvas 1246 vs 1293). — `pages/skin/browser.slint:55` (`x: 1054px + i * 127px`) and `:57` (underline width) — fix: `x: provider == "laby" ? 1101px : 1228px; width: provider == "laby" ? 85px : 65px;` so Critical ends at canvas 1293 and the 42px gap stays. Owner decision still open: mockups 20-22 show no source tabs.
- [P2] Empty-state figure reads as a grey cross, not a skin. Six flat `#777B83` rectangles, no outline, no shading between head, arms and body (shot: a T-shape). — `pages/skin/preview.slint:36-44` — fix: replace with a default-skin image (preferred), or as an interim give the head `#8D9199`, torso and legs `#5F636B`, arms `#6B6F77`, and a 1px `#42464E` outline on each part.
- [P2] Skins without art fall back to the "◈" text glyph, which relies on font fallback and is the same kind of glyph the r1 cape fix removed. — `pages/skin/skin-card.slint:60` — fix: draw the same head/figure silhouette as the preview (or an Icons entry) in a 108×112 box, colour `#8C9099FF`.
- [P2] Mockup 22 shows hearts on every cape card; the code hides hearts for capes (`if !root.cape`). — `pages/skin/skin-card.slint:64` — fix: remove `!root.cape &&` and let the controller decide save support for capes. If capes cannot be saved, this is an owner decision, not a bug.
- [P2] Secondary text is too small at 1180×760 (rendered about 8–9px): preview caption "No skin set on this account" 13px, error hint "Check your connection, then retry" 14px, drag caption 15px. — `pages/skin/preview.slint:51` (13px → 14px), `pages/skin/browser.slint:76` (14px → 15px), `pages/skin/preview.slint:78` (15px → 16px).
- [P3] Error copy is duplicated and shows the raw error chain: "Could not reach laby.net: could not connect (check your internet connection)" followed by "Check your connection, then retry". Still open from r1. — `pages/skin/browser.slint:69-76` and the status string set by vx-shell (`pages/skin/state.slint:11` default) — fix: status "Couldn't load skins from laby.net."; keep the single hint line.
- [P3] Category chevron is the Unicode glyph "⌄" (font fallback), while the Discover controls use Icons. — `pages/skin/browser.slint:50` — fix: `Image { x: 126px; y: parent.height / 2 - 9px; width: 18px; height: 18px; source: Icons.chevron-down; colorize: Tokens.muted; }` with `import { Icons } from "../../icons/icons.slint";`.
- [P3] Load more text box is `parent.width - 10px`, so its text ends at canvas 1282, 11px inside the grid edge at 1293. — `pages/skin/browser.slint:104` — fix: `width: parent.width;` (pill ends 1292, aligned to grid).
- [P3] Category menu closes on clicks inside the browser only; a click on the preview leaves it open. — `pages/skin/browser.slint:112-115` — fix: move the scrim to the page root (`pages/skin.slint`) or add a click-away handler on the preview.
- [P3] Skin button labels are 16px (`button.slint:42`) while Discover buttons are 17px. Mockup labels look closer to 17px. — `pages/skin/button.slint:42` — fix: `font-size: 17px;`.
- [P3] Top preview panel is 864px wide, leaving about 470px of empty wallpaper to its right (x 951 to 1420) above the 1334px browser. Mockup 20-22 has the same gap, so it is mockup-faithful, but it reads unfinished at this size. Judgement call: widen the preview or add a status strip. — `pages/skin/preview.slint:24` — fix (if changed): `width: 1334px;` and move the right-hand controls into the free space.

## Files to change

- /home/user/VortexMC/crates/vx-ui-slint/ui/pages/discover.slint (line 67 anchor, line 77 banner width)
- /home/user/VortexMC/crates/vx-ui-slint/ui/pages/discover/result_card.slint (line 31 Installing width, line 37 divider condition)
- /home/user/VortexMC/crates/vx-ui-slint/ui/pages/discover/results_panel.slint (line 51 CTA width, line 74/76 scroll track, line 82 loading-more)
- /home/user/VortexMC/crates/vx-ui-slint/ui/pages/discover/filter_panel.slint (lines 65-99 optional spacing, lines 68-69 and 99 font sizes)
- /home/user/VortexMC/crates/vx-ui-slint/ui/pages/discover/state.slint (lines 7-8 defaults, Rust controller preferred)
- /home/user/VortexMC/crates/vx-ui-slint/ui/pages/skin/button.slint (line 24 focus-on-click, line 42 label size)
- /home/user/VortexMC/crates/vx-ui-slint/ui/pages/skin/tab.slint (line 13 focus-on-click)
- /home/user/VortexMC/crates/vx-ui-slint/ui/pages/skin/arrow.slint (line 10 focus-on-click)
- /home/user/VortexMC/crates/vx-ui-slint/ui/pages/skin/skin-card.slint (line 17 cape-key, line 60 glyph, line 64 heart-focus focus-on-click and cape heart, line 17)
- /home/user/VortexMC/crates/vx-ui-slint/ui/pages/skin/browser.slint (lines 50, 55-57, 76, 104, 112-115)
- /home/user/VortexMC/crates/vx-ui-slint/ui/pages/skin/preview.slint (lines 36-44 figure, 51, 78)
- /home/user/VortexMC/crates/vx-ui-slint/ui/pages/skin/state.slint (line 11 default copy)

## Notes

- 1180×760 legibility: the smallest text on both pages is the Discover error hint (16px), Discover status line (16px), Skin error hint (14px), Skin preview caption (13px). They are readable at 1180 only when zoomed.
- "Loading…" states: no Discover or Skin shot is stuck on loading; both show the error state. The Skin default `content-state` is "loading" and status "Loading skins…" (state.slint). Whether it resolves depends on the vx-shell laby fetch, which is outside these files, and this audit cannot confirm it.
- Ready-state cards, open menus, the Capes view and the loaded-skin preview were judged from code only. A ready-state shot and a capes shot are the cheapest way to verify D2, D4, S2 and S5.
- Logo left unchanged, per owner.

Counts: Discover P1 0 · P2 5 · P3 6 (11) · Skin P1 2 · P2 5 · P3 6 (13) · total 24
