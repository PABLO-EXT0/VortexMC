# 05 Settings A audit (round 2): Appearance (Theme), Interface, Tab order, Home & startup, Motion & sound, Settings sidebar
Scope: shots 08–12 at 1920 (`/home/user/shots/r3-1920/`) and 1180 (`/home/user/shots/r3-1180/`), mockups Linux/37, 40, 41, 42, 51. Code under `crates/vx-ui-slint/ui/pages/`. Read-only; no build run.
Crops were checked at 150% for the banner, Launch button, Home row, Corner radius row and sidebar.

## Round 1 status (for this scope)
Fixed and confirmed in the new shots and code: dropdown values left-aligned (`controls.slint:39`); Corner radius label left-aligned (`interface.slint:18`); Launch button uses the vector play icon (`theme.slint:19`); NumberStep −/+ always drawn (`controls.slint:143–144`); tab-order hover is full-width and under the controls (`tab-order.slint:19`); chevrons 20 px and brighter (`tab-order.slint:23–28`); nav pill ends at x 436 (`nav.slint:9`); Security icon is shield and Storage icon is server (`nav.slint:17`).
Still open from r1: section-label x (P2), PERSONALIZATION y (P3), Home lock caption (P3, owner decision), sub-page title/back (P3, owner decision), subheading font (P3), nav icon weight (P3, owner decision), title family (P3).

## Settings > Appearance (Theme), shot 08
- [P3] Launch button content sits left in the 142 px button: about 22 px left padding against about 38 px right (icon at x 22, label ends near x 104). Mockup Linux/37 has the label at x≈54, so change this only for optical centring. — `pages/settings/theme.slint:19–20` — fix (optional): icon `x: 30px`, label `x: 60px`.
- [P3] "72%" glass value is 17 px while every other value on the page (dropdown text, hex field, Reset) is 16 px. — `pages/settings/controls.slint:172` — fix: `font-size: 16px;`.
- [P3] Hello card padding is uneven: about 21 px top and left, about 17 px bottom under the Launch button. — `pages/settings/theme.slint:15` — fix: `height: 131px;` (the Launch button stays at y 65).
- [P3] Banner image looks soft at 1920 when cropped. Check that the wallpaper source is at least 1778 px wide (2× the 889 px banner) before shipping. — `pages/settings/theme.slint:14` — fix: replace the asset if it is smaller; no code change.

## Settings > Interface, shot 09
- [P2] Dropdown and select values are small at 1180. Control text is 16 px, which renders at about 9.8 px on the 1180 canvas scale; "VortexMC", "Top tabs" and "Comfortable" are hard to read in `r3-1180/09`. — `pages/settings/controls.slint:39` — fix: `font-size: 17px;` (keeps 1920 values inside the 150 px text box).
- [P3] Corner radius is a stepper with −/+ glyphs. Mockup Linux/40 shows a plain bordered "12 px" button. The stepper is the better affordance, so this is an owner decision. — `pages/settings/controls.slint:131–149` — if the plain button is wanted: hide `dec` and `inc` glyphs and use a single TouchArea.
- [P3] Row label "Tab order & visibility" here does not match the sub-page heading "Tab order and visibility". — `pages/settings/interface.slint:14` — fix: keep the label, and change the heading text in `tab-order.slint:42` to "Tab order & visibility".

## Settings > Tab order & visibility, shot 10
- [P3] The sub-page keeps the "Interface" PageTitle above the "Tab order and visibility" subheading, with no back control. Mockup Linux/51 does the same, so this is an owner decision. — `pages/settings/tab-order.slint:40–42` — if changed: `PageTitle { value: "Tab order & visibility"; }` and delete the subheading Text on line 42.
- [P3] The subheading is Space Grotesk 24/600 while PageTitle is Inter 32/700, so two families sit on one page. This matches Linux/51, so flag only. — `pages/settings/tab-order.slint:42` / `pages/settings/controls.slint:8`.
- [P3] Home toggle and its up chevron are dimmed with no reason shown. Mockup Linux/51 also dims them. Owner decision: add a 13 px caption "Always shown" under the label (`x: 55px; y: 44px`) when `root.locked`. — `pages/settings/tab-order.slint:17,31`.

## Settings > Home & startup, shot 11
- [P2] "Community link / Edit link" row from Linux/41 is missing. It is hidden at `startup.slint:20` (`visible: false`), and no `edit_community_link` handler exists in `crates/` (grep is empty). This is a real mockup gap. Owner decision: wire the handler, or accept the gap. — `pages/settings/startup.slint:20`.
- Otherwise clean: rows sit on the 86.4 px pitch, toggles and controls right-align at x 1408, labels align at x 519. No Loading state on this page.

## Settings > Motion & sound, shot 12 (1920 and 1180)
- [P1] Shot 12 shows a "Preview sound / Play sound" row, but the code hides it (`visible: false`, `motion.slint:18`) and no `sound_preview` handler exists in `crates/` (grep is empty). If the shot reflects the current build, a dead button is on screen. Most likely the shot predates the hide, since shot 11 correctly omits the hidden Community link. Re-shoot and confirm the row is gone. If it is still visible, the `visible` binding is not taking effect, and the row must be removed from this page. — `pages/settings/motion.slint:18`.

## Settings sidebar (nav), shots 08–12
- [P2] Section labels (PERSONALIZATION, GAME, DATA, APPLICATION) start at x 118. The "Settings" title is at x 121, and the mockup labels align to it. Still open from r1. — `pages/settings.slint:45,47,49,51` — fix: `x: 35px;` on all four.
- [P2] Section labels are 14 px, which renders at about 8.5 px at 1180 and is barely legible in `r3-1180/08–12`. — `pages/settings.slint:45,47,49,51` — fix: `font-size: 16px;` (the longest label, APPLICATION, still fits in the 308 px column).
- [P3] PERSONALIZATION sits 29 px above its first item. GAME, DATA and APPLICATION sit 26 px above theirs. Still open from r1. — `pages/settings.slint:45` — fix: `y: 172px;`.
- [P3] Nav icons are 22 px outline strokes. Mockup Linux/37 uses heavier, filled-looking glyphs (solid house, filled grid, filled speaker). Owner decision on icon style. — `pages/settings/nav.slint:14`.
- [P3] Sidebar "Settings" title is Space Grotesk 34 px, while page titles are Inter 32 px. The mockup does the same, so flag only. — `pages/settings.slint:32` / `pages/settings/controls.slint:8`.
- Search box left edge is at x 116, section labels at 118 and the title at 121. Once the labels move to x 35, only the search box stays off the title edge, and that matches mockup Linux/37 (box at ≈117). No change.

## Files to change
- `crates/vx-ui-slint/ui/pages/settings.slint` (section labels x lines 45, 47, 49, 51; font-size; PERSONALIZATION y line 45)
- `crates/vx-ui-slint/ui/pages/settings/controls.slint` (ActionControl value font line 39; SettingRow range % font line 172; optional stepper line 131–149)
- `crates/vx-ui-slint/ui/pages/settings/theme.slint` (Launch group line 19–20 optional; card height line 15; asset check line 14)
- `crates/vx-ui-slint/ui/pages/settings/tab-order.slint` (heading naming line 42; optional caption line 31; title/back line 40–42)
- `crates/vx-ui-slint/ui/pages/settings/startup.slint` (Community link line 20: wire or accept)
- `crates/vx-ui-slint/ui/pages/settings/motion.slint` (Preview row line 18: re-shoot, then remove if still visible)
- `crates/vx-ui-slint/ui/pages/settings/nav.slint` (icon weight line 14, owner decision)

Counts: P1 1, P2 4, P3 12 (17 findings).
