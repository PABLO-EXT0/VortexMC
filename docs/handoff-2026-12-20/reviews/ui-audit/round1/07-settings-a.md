# 07 Settings A audit: Appearance (Theme), Interface, Tab order, Settings nav
Scope: shots 08, 09, 10 (1920 and 1180), nav as seen in 08–12 (1920), mockups Linux/37, 38, 40, 51. Code under `crates/vx-ui-slint/ui/pages/`.
Note: the right gutter (content panel ends at x 1451, 469 px to the canvas edge) is mockup-faithful (Linux/37, 38, 40, 51 all match). Not a bug. Left-side geometry (tabs 520/622/764, row pitch 86.4, control column 1198–1410, chevrons 1194/1257, toggles 1360) matches the mockups.

## Settings > Appearance (Theme tab), shot 08
- [P2] Dropdown values ("Custom", "Medium") are centred inside the 212 px control. Linux/37 left-aligns them about 20 px in from the left edge, with the chevron at the right. — `pages/settings/controls.slint:39` — fix: `Text { x: root.dropdown ? 20px : 12px; width: root.dropdown ? 150px : 188px; ... horizontal-alignment: root.dropdown ? TextHorizontalAlignment.left : TextHorizontalAlignment.center; }`. Buttons and the hex field stay centred, as in the mockup.
- [P2] Hero "Launch" button draws the triangle as a text glyph (`"▶   Launch"`), not from the icon set. The triangle sits high and the label is not optically centred. Linux/37 uses a vector play icon with the label at x≈54 inside the 142 px button. — `pages/settings/theme.slint:18` — fix: remove the glyph from the text. Add `import { Icons } from "../../icons/icons.slint";`, then `Image { x: 22px; y: 14px; width: 16px; height: 16px; source: Icons.play; colorize: #17191CFF; }` and `Text { x: 52px; y: 0px; width: 90px; height: 44px; text: "Launch"; color: #17191CFF; font-size: 16px; font-weight: 600; horizontal-alignment: left; vertical-alignment: center; }`.

## Settings > Interface, shot 09
- [P1] "Corner radius" label renders centred across the 889 px row (≈x 902–1024 at 1920). Every other label, and Linux/40, left-align it at x 519. — `pages/settings/interface.slint:18` — fix: `Text { x: 0px; y: 0px; width: 400px; height: parent.height; text: "Corner radius"; color: #F0F0F2FF; font-size: 19px; horizontal-alignment: left; vertical-alignment: center; }`. This matches the Accent colour row at `theme.slint:23`, which sets the same props.
- [P2] The five select rows on this page (Application layout, Navigation, Density, Typeface, Title bar) get the centred-value problem from `controls.slint:39`. Fixed by the same change as above.
- [P3] Corner radius is a stepper whose −/+ glyphs appear only on hover (`controls.slint:143–144`). At rest it reads as a plain button with no affordance. — fix: drop the `if dec.has-hover || inc.has-hover` guards on both Text elements (`controls.slint:143,144`) and colour them #B5B8C0FF permanently.

## Settings > Tab order & visibility, shot 10
- [P2] Row hover highlight covers only the first 600 px (`hover := TouchArea { width: 600px; ... }`, `tab-order.slint:31`). The highlight drops when the pointer moves over the chevrons or toggle. — fix: set `hover := TouchArea { width: parent.width; height: root.height; }` and move that line to just after `Rule` (before `up :=`). It is currently the last child, so widening it in place would sit on top of the chevrons and toggle and swallow their clicks.
- [P3] Up/down chevrons are 18 px `#D7D8DC`. They look dim and undersized next to the 48 px toggles. Linux/51 has brighter, larger chevrons. — `tab-order.slint:22,26` — fix: `width: 20px; height: 20px; x: 11px; y: 12px;` and `colorize: #F0F0F2FF;`.
- [P3] The Home toggle is locked at 50 % opacity with no reason shown. — `tab-order.slint:29` — fix: add a 13 px caption under the label, e.g. `Text { x: 55px; y: 44px; text: "Always shown"; color: #9699A1FF; font-size: 13px; }`, shown only when `root.locked`. Or add a tooltip. Linux/51 has no caption, so treat this as an owner decision.
- [P3] Page title still reads "Interface" above the "Tab order and visibility" subheading. The sub-page therefore has two headings at different sizes and no back control. Linux/51 does the same. Owner decision. — `tab-order.slint:39–41` — if changed: `PageTitle { value: "Tab order & visibility"; }` and delete the subheading Text at line 41.
- [P3] The subheading "Tab order and visibility" is Space Grotesk 24/600, while PageTitle is Inter 32/700. Two families sit on one page. This matches Linux/51, so flag only. — `tab-order.slint:41` / `controls.slint:8`.

## Settings nav (sidebar, shots 08–12, 1920)
- [P2] Active pill runs to the panel's right border (1920: x 106 → 456). Linux/37 stops at x 436, a 21 px inset. — `pages/settings/nav.slint:9` — fix: `width: 330px;` (x 20 + 330 = 350; panel is 371 wide, so 21 px right inset).
- [P2] Section labels (PERSONALIZATION, GAME, DATA, APPLICATION) start at x 118. The "Settings" title is at x 121 and the mockup labels align there. — `pages/settings.slint:39,41,43,45` — fix: change `x: 32px` to `x: 35px` on all four Text elements.
- [P2] "Security & privacy" uses the lock-keyhole icon. Linux/37 shows a shield-with-check. — `pages/settings/nav.slint:17` — fix: `Icons.lock-keyhole` → `Icons.shield` (`icons/icons.slint:90`).
- [P2] "Storage" uses the database cylinder. Linux/37 shows stacked server bars. — `pages/settings/nav.slint:17` — fix: `Icons.database` → `Icons.server` (`icons/icons.slint:88`).
- [P3] Nav icons are 20 px thin outlines. The mockup icons read heavier (solid house, filled grid, filled speaker). — `pages/settings/nav.slint:14` — fix: enlarge to 22 px (`x: 21px; y: 12px; width: 22px; height: 22px;`) and check whether filled variants exist in the icon set. Owner decision on the style.
- [P3] The PERSONALIZATION label sits 29 px above its first item. GAME, DATA and APPLICATION sit 26 px above theirs. — `pages/settings.slint:39` — fix: `y: 169px` → `y: 172px`.
- [P3] The sidebar "Settings" title is Space Grotesk 34 px, while page titles are Inter 32 px. The mockup does the same, so flag only (also `settings.slint:26` vs `controls.slint:8`).

## Files to change
- `crates/vx-ui-slint/ui/pages/settings/controls.slint` (dropdown Text alignment line 39; NumberStep hover guards lines 143–144)
- `crates/vx-ui-slint/ui/pages/settings/theme.slint` (Launch button, line 18; add Icons import)
- `crates/vx-ui-slint/ui/pages/settings/interface.slint` (Corner radius label, line 18)
- `crates/vx-ui-slint/ui/pages/settings/tab-order.slint` (hover TouchArea lines 31 and placement; chevrons lines 21–26; locked caption line 29; title/subheading lines 39–41)
- `crates/vx-ui-slint/ui/pages/settings/nav.slint` (pill width line 9; icon mapping line 17; icon size line 14)
- `crates/vx-ui-slint/ui/pages/settings.slint` (section label x lines 39, 41, 43, 45; PERSONALIZATION y line 39)

Counts: P1 1, P2 8, P3 8 (17 findings).
