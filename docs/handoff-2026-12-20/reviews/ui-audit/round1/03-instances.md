# Audit 03 — Instances page

Scope: shots `r2-1180/04-instances.png`, `r2-1920/04-instances.png`, `r2-empty-1180/02-instances.png`; mockups `Linux|Windows/17-Instances-Cards`, `18-Instances-Compact`, `19-Instances-Sort`. Code read only; nothing built or run.

Coordinates: canvas-space px. The list panel starts at x 0 of the page, and the page sits at x 86 in the 1920 canvas (`app.slint:69`), so "abs" below means page-x + 86.

Evidence gaps: the r2 set has no screenshot of the compact (list) view, the open sort popup, hover states, or the broken-folder state. Findings on those come from code and the mockups. The r2-1180 set seeds 4 instances with no covers; the r2-1920 set seeds 6 with covers. The 1180 shot is the only one that shows the no-cover state. "Loading instances…" is the known out-of-scope state, noted once.

## Instances

- [P1] Compact view: the Play and Settings icons sit about 6px to the right of their own hover box and click box. Clicking the icon does nothing, and the hover pill misses the icon. Play icon at x 1224–1244, hit box at x 1174–1218. Settings icon at x 1287–1307, hit box at x 1237–1281. — `pages/instances/compact-row.slint:39,45` (hover rects), `:49-54` (hit areas), `:66-70` (focus) — fix: Play hover rect, `play-area`, `play-focus` and focus ring: `x: parent.width - 182px` → `parent.width - 144px` (lines 39, 51, 56, 69). Settings hover rect, `settings-area`, `settings-focus` and focus ring: `x: parent.width - 119px` → `parent.width - 81px` (lines 45, 54, 66, 70). These are the values the file's own comments give (lines 38, 44).

- [P1] Broken-folder rows are clipped or hidden once there are 4+ instances. In grid mode they are placed at y = 25 + ceil(n/3)·310 = 645 for n = 4–6, so only 6px shows at the bottom of the 651px panel. For n ≥ 7 they are fully off-panel. In compact mode they are placed at y = 10 + n·104 and are hidden from about n = 7. They are also outside the Flickable, so they do not scroll. — `pages/instances.slint:108-116` (y formula at `:109`) — fix: move the `for broken[index]` block inside the Flickable (before line 64) with `y: (root.compact ? 10px : 25px) + index * 64px`. Offset the cards down by `root.broken-instances.length * 64px`: grid card y at `:67`, compact row y at `:79`, and content-height at `:63`.

- [P2] A card's cover (top 158px) is a dead click zone. Only the lower 130px opens the instance, and the cover looks clickable. — `pages/instances/card.slint:30` (`card-area` has no `clicked`) and `:56` (`open-area` starts at y 158) — fix: add `clicked => { root.open-requested(root.instance-id); }` to `card-area` at card.slint:30.

- [P2] An instance with no cover renders as an empty dark box for its top 158px. Three of the four cards in the 1180 shot look like this. The compact thumbnail is an empty outlined square. — `pages/instances/card.slint:32`; `pages/instances/compact-row.slint:28-30` — fix: in the card, add `if root.cover.width == 0 : Rectangle { x: 0; y: 0; width: parent.width; height: 158px; background: #25272CFF; Image { x: (parent.width - 48px) / 2; y: 55px; width: 48px; height: 48px; source: Icons.box; colorize: #FFFFFF40; } }` (`Icons.box` exists in `icons/icons.slint`). In the compact row, use `background: #25272CFF` and a 22px icon centred in the 56px box.

- [P2] Empty-state text floats in the upper third. It sits at y 232 in a 651px panel, so its centre is 247 against a panel centre of 325. Loading text is at y 246, so the text jumps 14px when loading ends. There is no call to action. — `pages/instances.slint:93` (y), `:90-99` (empty block) — fix: set `y: 310px` for both states. Add a "New instance" button (reuse `toolbar.slint:58-70` styling, width 225, height 48) at y 350 when the empty state shows with no query, no filter and no error, wired to `create-requested`.

- [P2] The New instance button's icon and label group sits right of centre. The left inset is about 36px and the right about 49px. The mockup has the same offset, so this is a deliberate deviation. — `pages/instances/toolbar.slint:63-64` — fix: icon `x: 42px` (was 36); label `x: 74px; width: 120px; horizontal-alignment: left` (was x 64, width 140).

- [P2] The "Instances" title sits about 3px above the control row centre. The title is at y 25 with no vertical alignment, while search, sort and New instance are at y 28 with height 48. — `pages/instances/toolbar.slint:21` — fix: `y: 28px; height: 48px; vertical-alignment: center;`.

- [P2] Grid and list toggle icons sit about 5–6px above the filter tab labels. Icons are at y 110 (centre 120), while the tab labels are at 105+9 with 20px text (centre about 126). — `pages/instances/toolbar.slint:92-107` — fix: toggle backgrounds `y: 105px` (lines 92, 100); hit areas and focus rings `y: 102px` (lines 95, 97, 103, 105); icons `y: 116px` (lines 94, 102).

- [P2] The card grid's left edge (abs 116) does not line up with the title, tabs and search (abs 122). The right edge also falls short of the New instance button (abs 1406). Card width 420 and gap 18 give a 1296px run inside a 1354px Flickable. The mockup has the same drift, so this is a deliberate deviation: cards would move to 416px wide, starting at x 35 in the Flickable (abs 122) and ending at abs 1406, matching the header on both sides. — `pages/instances/style.slint:5` (`card-width`), `pages/instances.slint:66` (`x: 29px`) — fix: `card-width: 416px` in style.slint:5, and `x: 35px + mod(index, 3) * (InstanceStyle.card-width + InstanceStyle.card-gap-x)` at pages/instances.slint:66.

- [P2] "New instance" goes to Discover, not to a creation flow. The label promises a create action. — `ui/host/instances.slint:35` (`create-requested => { Nav.go("discover"); }`) — fix: point it at the real create flow, or relabel the button ("Browse modpacks") if Discover is the intended destination. This needs an owner decision.

- [P2] Repair and Remove on broken rows can never fire. The page declares the callbacks, but the host never binds them, and `InstancesState` has no repair or remove callbacks. The labels are also bare text that reads like a link, not a button. — `pages/instances.slint:44-45` (declared), `ui/host/instances.slint:1-18` (missing), `pages/instances.slint:114-115` — fix: add `callback repair(string); callback remove(string);` to `InstancesState`, bind `repair-requested(id) => { InstancesState.repair(id); }` and `remove-requested(id) => { InstancesState.remove(id); }` in the host, and style the enabled labels as small buttons (background `#FFFFFF14`, radius 8, height 28).

- [P2] The search TextInput has no vertical alignment. Its placeholder is centred, so typed text may sit on a different line. Verify in the running app. — `pages/instances/toolbar.slint:30` (placeholder, centred) vs `:32-34` (TextInput, unset) — fix: add `vertical-alignment: center;` to `search-input`.

- [P2] The content column is anchored left. It sits at x 86 with a 1356px width, which leaves 478px empty on the right at 1920. The mockup does the same, so confirm this is intended. If you want it centred, the page x in `app.slint:69` is the lever (outside this page's files). — `ui/app.slint:69`, `pages/instances/style.slint:2`-`:50` — fix: owner decision; if centring, set the page x to (1920 − 1356) / 2 = 282.

- [P3] The filter tab hover and pressed boxes have no horizontal padding. The label sits at x 0 inside a box with hard-coded widths (62/116/102/96), so the highlight hugs the text, and "Modded" gets 38px of empty highlight. — `pages/instances/toolbar.slint:73-81` — fix: label `x: 12px`, box `x` minus 12px, box width = measured label width + 24px.

- [P3] The sort popup background is warm (`#1B1815F0`), while every other panel uses the neutral `#141415E0`. — `pages/instances/toolbar.slint:112` — fix: `background: #141415F2`.

- [P3] The sort trigger fill is a light translucent white (`#FFFFFF24`), placed next to a near-black search field (`#121316C8`). The two controls look mismatched. The mockup does the same. — `pages/instances/toolbar.slint:42` vs `:26` — fix: use one fill token for both, e.g. `#121316C8` with `#FFFFFF30` border.

- [P3] The sort chevron is inset 12px from the right edge, while its label is inset 19px from the left. — `pages/instances/toolbar.slint:46` — fix: `x: 188px` (225 − 18 − 19).

- [P3] The sort popup is 156px tall with 6px top padding and 9px bottom padding. — `pages/instances/toolbar.slint:111` and `:114` — fix: `height: 153px` (6 + 3·47 + 6).

- [P3] Flickable content height overshoots by 22px, which leaves dead scroll space. The correct value is 25 top + 25 bottom + 310 per row − 310 − 22 = 28. — `pages/instances.slint:63` (`50px + ceil(...)`) — fix: `28px + ceil(root.instances.length / 3.0) * InstanceStyle.card-row-pitch`.

- [P3] Card cover height is hard-coded at 158px in three places, while `InstanceStyle.card-cover-height` (158px) is declared and unused. — `pages/instances/card.slint:30,32,56`; `pages/instances/style.slint:7` — fix: use `InstanceStyle.card-cover-height` in card.slint.

- [P3] Separators are inconsistent. The grid meta line uses "  /  ", while the compact row uses "   /   " (`compact-row.slint:32`). The grid playtime uses "   ·   " (`card.slint:37`), while the compact row has no dot. — fix: standardise on "  /  " for loader/version and "   ·   " for playtime/last-played in both views.

- [P3] The compact separator line is `parent.width - 70px`, which gives a right inset of 34px against a left inset of 36px. — `pages/instances/compact-row.slint:71` — fix: `width: parent.width - 72px`.

- [P3] Corner radii for similar controls are mixed. Header controls are 11px. Card icon boxes are 9px (`card.slint:41,48`). Compact icon boxes are 10px (`compact-row.slint:39,45`). View toggles are 8px (`toolbar.slint:92,100`). Broken rows are 9px. — fix: standardise icon hit boxes on 10px and header controls on 11px.

- [P3] Broken rows are inset 28px, which matches neither the header inset of 36px nor the grid's 30px. — `pages/instances.slint:110` — fix: `x: 36px; width: parent.width - 72px`.

- [P3] The compact view has no column headers and no instance count, so it is hard to scan. Suggestion: add a 32px header row ("Name · Played · Last played") and a count in the title ("Instances · 6").

## Files to change

- `crates/vx-ui-slint/ui/pages/instances/compact-row.slint` (P1 hit boxes, thumbnail fallback, separator)
- `crates/vx-ui-slint/ui/pages/instances.slint` (P1 broken rows, card x, empty state, content height, broken-row inset)
- `crates/vx-ui-slint/ui/pages/instances/card.slint` (cover click, no-cover fallback, cover height)
- `crates/vx-ui-slint/ui/pages/instances/toolbar.slint` (title alignment, toggles, New instance, search, tabs, sort popup and trigger)
- `crates/vx-ui-slint/ui/pages/instances/style.slint` (card width 416px)
- `crates/vx-ui-slint/ui/host/instances.slint` (New instance route, repair/remove wiring)
- `crates/vx-ui-slint/ui/app.slint` (left-anchored page x, owner decision only)

## Counts

P1: 2 · P2: 11 · P3: 12 · Total: 25
