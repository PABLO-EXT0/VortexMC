# Audit 03 (round 2): Instances and Horizon

Scope: `r3-1180/04-instances.png`, `r3-1920/04-instances.png`, `r3-empty-1180/02-instances.png`, `r3-1180/07-horizon.png`, `r3-1920/07-horizon.png`, `r3-empty-1180/04-horizon.png`. Mockups `Linux/17-Instances-Cards`, `18-Instances-Compact`, `19-Instances-Sort`, `25-Horizon`. Code read only; nothing built or run.

Evidence gaps:
- The live set has no compact view, no open sort popup, no broken-folder rows, and no populated Horizon state (no instances, no builds). Those findings come from code and mockups. The live Horizon shots show the empty state only. Mockup 25 is the populated reference.
- The live instances set is 4 seeded instances with no covers. The mockups show 6 with covers.
- "Loading instances…" is the known out-of-scope state. It does not appear in any shot. The instance controller is not wired: no `InstancesState` reference exists in any `.rs` file under `crates/`. Noted once.
- Horizon controller is wired (`crates/vx-shell/src/pages/horizon.rs`).

Measurement method: 1920 shots measured with zoomed crops. The 1180 shots are the same canvas at about 0.615 scale.

## r1 status (P1/P2 from `r1/03-instances.md` and `r1/06-horizon.md`)

Fixed (confirmed in code and/or screenshot):
- Instances P1 compact Play/Settings hit boxes: fixed. Play hit box x = width−144, icon centre = width−122 (matches). Settings hit box x = width−81, icon centre = width−59 (matches). Code-verified only.
- Instances P1 broken-folder rows clipped: fixed. Rows are inside the Flickable and offset by the broken count. Code-verified only; no broken rows seeded.
- Instances P2 card cover dead zone: fixed (`card.slint:31`).
- Instances P2 no-cover empty box: fixed in grid. Cube icon is visible in the 1920 and 1180 shots.
- Instances P2 empty state floats high: fixed. Text now at y 310 and "New instance" CTA at y 350. Visible in the empty-1180 shot.
- Instances P2 New instance label/icon off-centre: fixed. Icon and label group measure about 1223–1367 inside a 1181–1406 button.
- Instances P2 title vertical alignment: fixed (`toolbar.slint:21`).
- Instances P2 toggle icons above tab labels: fixed. Zoom shows both centred at about y 274–275.
- Instances P2 card grid edges vs header: fixed. Cards span 122–1406, matching the header.
- Instances P2 search text vertical alignment: fixed (`toolbar.slint:34`).
- Instances P3 sort popup colour, height, chevron inset, sort trigger fill, Flickable overshoot, cover-height token, compact separator width, broken-row inset: all fixed in code.
- Horizon P2 remove modal not centred: fixed (dialog at canvas 700,435 with 520×210 is centred).
- Horizon P2 remove button primary: fixed (danger variant in `action_button.slint:35,37`).
- Horizon P2 current step not identifiable: fixed (ring plus dot, `horizon.slint:105-110`).
- Horizon P2 connectors always accent: fixed. Connectors are grey in the empty shot.
- Horizon P2 glass too transparent: fixed (`glass_card.slint:2`, `#15171CE0`).
- Horizon P3 border, header loading y, update button y, step pitch, instance card y/height, disk/installed y/height, skeleton heights, "+N more builds" size, modal button row, Escape and scrim dismiss, glyph icons: all fixed.

Still open or partly open:
- Instances P2 "New instance" still routes to Discover (`host/instances.slint:39`). Owner decision.
- Instances P2 Repair and Remove: host bindings now exist (`host/instances.slint:37-38`), but nothing handles `InstancesState.repair` or `remove`. The buttons cannot do anything yet.
- Instances P2 content column left-anchored, 479 px empty at right on 1920 (owner decision).
- Instances P3 compact view has no column headers or instance count (not in any shot).
- Instances P3 tab hover boxes still use fixed widths (`toolbar.slint:75`).
- Horizon P2 "×" remove control still present on non-in-use builds, and not in mockup 25 (`horizon.slint:171-177`).
- Horizon P2 two visual systems for 1 vs 2+ instances (code only).
- Horizon P3 unused properties and host `loading` default `true` (`host/horizon.slint:25`).
- Horizon P3 empty state has no next action on Installed builds.

## Instances

- [P2] "New instance" still opens Discover, not a create flow. The label promises a create action, and the grid empty state and the toolbar both use it. — `ui/host/instances.slint:39` (`create-requested => { Nav.go("discover"); }`) — fix: point it at the real create flow, or relabel to "Browse modpacks" if Discover is intended. Owner decision.

- [P2] Repair and Remove on broken rows are visually enabled when `actionable` is true, but clicking them does nothing. The host now forwards `repair-requested` and `remove-requested` to `InstancesState.repair` / `.remove`, and no Rust handler exists for either (`grep` finds no `InstancesState` in any `.rs`). — `ui/host/instances.slint:37-38`, `ui/host/instances.slint:18-19`, `ui/pages/instances.slint:104-105` — fix: wire `InstancesState.repair` and `.remove` in the instances controller. Until then, set `actionable: false` for all broken rows so they render disabled rather than looking live.

- [P2] Empty-state heading is weak. "No instances yet" is 18 px muted grey, which is smaller and quieter than the 36 px title and the CTA below it. At 1180 it is about 11 px tall, close to unreadable. — `ui/pages/instances.slint:111-118` — fix: `font-size: 22px; font-weight: 600; color: Tokens.ink; y: 298px; height: 34px;` (keeps the centre at 315, and the CTA stays at y 350).

- [P2] Card secondary text is too small at 1180. Meta line is 17 px and playtime line is 15 px on canvas, which is about 10 px and 9 px at 1180. Playtime and last-played are the dimmest text on the card. — `ui/pages/instances/card.slint:40,43` — fix: meta `font-size: 18px;` (line 40), playtime `font-size: 16px;` (line 43). Keep the 22 px name as is.

- [P2] Content column is left-anchored. On 1920 the panel runs 86–1441 and leaves 479 px empty at right, which reads as unfinished against the full-width header in the mockups. Owner decision. — `ui/app.slint:69`, `ui/pages/instances/style.slint:2` — fix: if centring, set the page x to (1920 − 1356) / 2 = 282.

- [P3] Compact view has no column headers and no count in the title. Hard to scan once there are more than 5 rows. Suggestion from r1, still open. — `ui/pages/instances.slint:78-88`, `ui/pages/instances/toolbar.slint:21` — fix: add a 32 px header row ("Name · Played · Last played") above the rows, and set the title to "Instances · {n}".

- [P3] Filter tab hover and pressed boxes have fixed widths (52/100/96/102) with the label at x 12. "Modded" leaves about 23 px of empty highlight on the right and about 12 px on the left. The box should hug the measured text plus 24 px. — `ui/pages/instances/toolbar.slint:73-81` — fix: set each box width to label width + 24px and centre the label inside it.

- [P3] Corner radii are still mixed across the header. Search and sort are 11 px, toggles are 8 px, card hit boxes are 10 px, and card icon boxes are 8 px. — `ui/pages/instances/toolbar.slint:26,42,92,100`, `ui/pages/instances/card.slint:46,53` — fix: use 10 px for all icon hit boxes and toggles, and 11 px for header controls.

- [P3] Grid card placeholder cover shows a cube at 48 px. In the 1920 shot the cube looks fine, but Horizon's gradient cover reads as a stock image next to the other placeholders. Consider a neutral placeholder for all covers without art. — `ui/pages/instances/card.slint:34-37`.

- [P3] "Loading instances…" is the known out-of-scope state. Not in any shot. Noted once.

## Horizon

- [P2] Per-row "×" remove control is still in code for non-in-use builds. It does not appear in the live shots (no builds seeded), and it is not in mockup 25. The size text also ends at canvas x 655, while mockup 25 has it at 693, so the row layout diverges from the mockup. — `ui/pages/horizon.slint:169-177` — fix: delete the `if !build.in-use: LinkHit { … }` block (lines 171-177). Move the size text to `x: 468px; width: 100px;` (line 170) so its right edge lands at 568 in the row, matching mockup 25 (canvas 693).

- [P2] "Instances ›" link right edge sits 11 px inside the buttons below it. The chevron ends at page x 1330, but "Create instance" and "Open" end at 1341. The live empty shot shows the chevron at canvas 1416 against the button at 1427. — `ui/pages/horizon.slint:144-147` — fix: `LinkHit { x: 1207px; y: 20px; width: 134px; height: 40px; … }`. The chevron at `x: 118px` then ends at 1341.

- [P2] "+ N more instances" floats at x 860–1180, which is disconnected from the link and the button column. It should align to the "Instances" text, whose right edge is at page x 1300. — `ui/pages/horizon.slint:143` — fix: `x: 1000px; width: 300px;` (right edge 1300).

- [P2] Two visual systems for 1 vs 2+ instances still exist. A single instance uses 56 px cover, 22 px name, 134×48 Open. Two or more use 44 px cover, 18 px name, 110×36 Open. Not visible in the shots (only empty state live), so judged from code and mockup 25. — `ui/pages/horizon.slint:36-38,48-50` — fix: use the single-instance geometry (56 px cover, 22 px name, 134×48 Open) for every row, and set the card height to `170px + 62px * (min(n,2) - 1)`.

- [P3] Empty-state copy is not vertically centred on the "Create instance" button. The 17 px text sits at y 91 (centre about 101), and the button is at y 85–133 (centre 109). In the live shot the text is 8 px above the button centre. — `ui/pages/horizon.slint:148` — fix: `y: 99px;`.

- [P3] Installed builds empty state is a dead end. A 350 px card holds one line of text and no action, which leaves about two-thirds of the card empty. — `ui/pages/horizon.slint:160` — fix: add an ActionButton "Check for new build" at `x: 39px; y: 150px` that calls `root.check-update()`, shown when `builds.length == 0 && !loading`.

- [P3] Installed builds card (653 px) and Disk use card (707 px) have unequal widths. Mockup 25 uses the same split, so this is deliberate. Flag only if you want equal columns. — `ui/pages/horizon.slint:158,182`.

- [P3] Secondary text on Horizon is 14–17 px on canvas, which is about 9–10 px at 1180. Build meta, empty-state copy and Create-instance label are the worst. — `ui/pages/horizon.slint:49,148,160,168` — fix: raise the 14 px meta to 16 px (line 49) and the 17 px empty-state and build text to 18 px (lines 148, 160, 168).

- [P3] Host default `loading` is `true`. Page default is `false`. If the controller ever stops clearing it, the skeletons and "Loading Horizon details…" stay forever. — `ui/host/horizon.slint:25` — fix: `in-out property<bool> loading: false;`.

- [P3] Unused properties remain on the page and host: `ui-scale`, `instance-name`, `instance-cover`, `has-instance-cover`, `instance-version`, `instance-build`, `instance-state`, `task-progress`. The "Working…" bar (line 130) is always indeterminate. — `ui/pages/horizon.slint:55-63,74`, `ui/host/horizon.slint:5-24` — fix: delete the unused properties, or drive the bar with `value: root.task-progress / 215px` when the value is known.

## Files to change

- `crates/vx-ui-slint/ui/pages/instances.slint` (empty-state heading, lines 111-118)
- `crates/vx-ui-slint/ui/pages/instances/card.slint` (meta and playtime font sizes, lines 40 and 43; radii, lines 46 and 53)
- `crates/vx-ui-slint/ui/pages/instances/toolbar.slint` (tab hover box widths, lines 73-81)
- `crates/vx-ui-slint/ui/host/instances.slint` (New instance route, line 39; `actionable` on broken rows, lines 37-38)
- `crates/vx-ui-slint/ui/app.slint` (page x, owner decision, line 69)
- `crates/vx-ui-slint/ui/pages/horizon.slint` (lines 36-38, 48-50, 143-148, 160, 168, 169-177, 49, 55-63, 74, 130)
- `crates/vx-ui-slint/ui/host/horizon.slint` (line 25, and unused properties at lines 5-24)
- Instances controller (not in `ui/`): wire `InstancesState.repair` and `.remove` handlers.

## Counts

Instances: P1 0 · P2 5 · P3 6 (11 total)
Horizon: P1 0 · P2 4 · P3 7 (11 total)
Combined: P1 0 · P2 9 · P3 13 (22 total)
