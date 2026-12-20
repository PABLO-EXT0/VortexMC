# 10 · Instance pages audit (Overview, Content, Saves, Diagnostics, Settings)

Scope: shots 17–21 at 1180 and 1920 (`/home/user/shots/r2-1180/`, `r2-1920/`), mockups 26–36 and 50 (Linux set; the Windows set was not diffed), code under `crates/vx-ui-slint/ui/` (`app.slint`, `pages/instance.slint`, `pages/instance/*`, `pages/instance_more.slint`, `pages/instance_more/*`).
Known out of scope: every instance tab shows "Loading instance…" / blank name, cover, stats and detail values because the instance controller is not wired. Data-driven text (stats, names, versions, Settings values) was judged statically only.
Measurements: label x-positions were taken from pixel scans of the screenshots and mockups. Code positions are page-relative to the instance origin abs (86, 139) unless noted.

## Instance chrome, all tabs (affects Saves, Diagnostics, Settings)
- [P1] On Saves, Diagnostics and Settings the whole instance header is gone: no back arrow, cover, "Northstar" title, Launch button or tab bar. Only the panel is drawn, starting at y≈332. Shots 19, 20, 21 at both sizes. Mockups 31–36 all show the header and tab bar. Cause: `InstanceMorePage` is a sibling of `InstancePage` at window root, not inside it. — `app.slint:93-100` — fix: move `InstanceMorePage` inside `InstancePage` (the `@children` slot already exists) and in `app.slint:75` change the visible condition to `visible: Nav.route == "instance";` so the header stays on every instance tab. Then pass `InstanceMorePage { x: 0px; y: 0px; width: 1392px; height: 676px; ... }` as a child.
- [P1] Even once the page is inside the header frame, Saves/Diagnostics/Settings panels use hard-coded window coordinates (`x: 86px; y: 332px`), so they would sit one frame off. — `pages/instance_more.slint:52`, `:62`, `:73` — fix: change each `x: 86px; y: 332px;` to `x: 0px; y: 0px;`. Keep heights 574 / 574 / 672 (they match mockups 31 and 35 at 331–905 and 36 at 331–1004).
- [P2] Container chrome is drawn twice on the three tabs. The `@children` host draws its own 1392×676 panel with border and radius 22 (`pages/instance.slint:195-200`), and the Saves/Diagnostics/Settings panels draw their own panel on top at a different height and radius. — `pages/instance.slint:195-200` — fix: make that container `background: transparent; border-width: 0px;` (or remove it) so only the inner panel draws.
- [P2] Header tab labels are too small. Shot 17 "Overview" measures 75 px wide, mockup 26 measures 87 px. Ratio is ≈1.15 on all five tabs ("Saves" 46 vs 52, "Diagnostics" 91 vs 105). — `pages/instance.slint:123` (`font-size: 17px`) — fix: `font-size: 19.5px;`.
- [P2] Header tab label x-positions are 3–4 px left of the mockup. Measured mockup 26 text starts 126 / 255 / 368 / 462 / 609. Code gives 125 / 250 / 364 / 457 / 604 for Overview / Content / Saves / Diagnostics / Settings. Overview is correct. — `pages/instance.slint:120` — fix: tab `x` values become Content `168px`, Saves `281px`, Diagnostics `375px`, Settings `522px` (text x = tab.x − 8 + 8, glyph bearing ≈ 1 px). Recheck the underline `w` after the font change: Overview 87, Content 71, Saves 52, Diagnostics 105, Settings 73.
- [P3] Launch label is a glyph run "▶   Launch" centred as one string. Mockup 26 has a play icon at left x≈28 px and the label starting at x≈70 px. — `pages/instance.slint:117` — fix: `Image { x: 28px; y: 16px; width: 16px; height: 16px; source: Icons.play; colorize: #25211BFF; }` (import `../icons/icons.slint`) and set the Text `x: 66px; width: 110px; horizontal-alignment: left;`.
- [P3] Back arrow and cover placeholder use text glyphs ("←", "✦"). Mockup 26 uses a 24 px line arrow. — `pages/instance.slint:85`, `:99` — fix: replace with `Icons.arrow-left` at 24×24 centred in the 48×52 hit box, colour `#E5E5EAFF`.
- [P3] Loading and failed states are out of scope; noted once. — `pages/instance.slint:139-152`.

## Overview (shot 17, mockup 26)
- Verified OK: stat cards, health card, details card, stat columns and Open health button match mockup 26 to within 1 px. Stat values are data-driven and could not be judged.
- [P2] Details value column ends 5 px short of the card's right padding. Code right edge is x 1432 (page 665), mockup is 1437. — `pages/instance/overview.slint:34` — fix: `x: 305px; width: 325px;` (row-relative, so the right edge is 630 → abs 1437).
- [P3] Health warning icon is the text glyph "⚠". Mockup has a filled 26 px warning triangle at x≈130–156. — `pages/instance/overview.slint:21` — fix: `Image { x: 44px; y: 122px; width: 26px; height: 26px; source: Icons.triangle-exclamation-point; colorize: Tokens.accent; }`.

## Content (shot 18 loading, mockups 27, 28, 29, 30)
- [P1] Build-profile overlay is drawn before the divider and the rows, so both paint over it. The divider at y 224 (abs 555) cuts through the "Performance" row. The "Release" row (abs ≈625–672) also sits under the row-area TouchArea at `content.slint:116`, so clicks there are lost. — `pages/instance/content.slint:82-90` (overlay) vs `:91` and `:96-117` — fix: move the whole `if root.profile-menu-open && root.is-horizon: Rectangle { … }` block (lines 82–90) to after line 126, at the end of the component, so it draws last.
- [P2] Overlay geometry is off from mockup 30. Mockup options centre at y 557 / 604 / 651 and the overlay spans 527–683. Code centres are 554 / 601 / 648 and the box is 149 tall. — `pages/instance/content.slint:83` (`height: 149px`) and `:85` (`y: 4px + i * 47px`) — fix: `height: 156px;` and `y: 6px + i * 47px;`.
- [P2] Tab underline positions: the Shaders label is 2 px right of the mockup (code 404, mockup 402); Resource packs is 3 px left (code 215, mockup 218). — `pages/instance/content.slint:47` — fix: Resource packs `x: 131px`, Shaders `x: 316px`.
- [P2] Row action icons are text glyphs. Folder "▣", info "ⓘ" and trash "▤" do not read as folder, info and trash. Mockup 27 uses 20 px line icons in grey `#C1C4C9` centred at y≈692. — `pages/instance/content.slint:109`, `:111`, `:113` — fix: swap for `Image { width: 20px; height: 20px; source: Icons.folder / Icons.info / Icons.trash; colorize: #C1C4C9FF; }` at x 1256 / 1327 / 1402 (row-relative 1131 / 1202 / 1277) and vertically centred at y 692 abs (row-relative 47 minus 10 → `y: 37px`).
- [P2] Row icon glyphs are off-centre. Icons sit at centre y≈700 abs (code `y: 40px; height: 30px`) against the toggle centre at 696 and the mockup icon centre at 692. — `pages/instance/content.slint:109`, `:111`, `:113` — fix: as above, `y: 37px` with a 20 px icon, so centre = 692.
- [P3] Row-action glyph colour is `#D8D8DCFF`; mockup uses `#C1C4C9`. — `pages/instance/content.slint:109`, `:111`, `:113` — fix: change `#D8D8DCFF` to `#C1C4C9FF` (hover stays `Tokens.accent`).
- [P3] Mod information panel is 497 px tall while the content panel is 676 px, so the frame jumps when mod info opens. — `pages/instance.slint:162` — fix: `height: 676px;` (or, if the short panel is intended, document it in decisions.md).

## Item toggle (mockups 27–30, row toggles)
- [P2] Unchecked knob is `#252831` on track `#4A4D55`, so the knob is nearly invisible. Mockup 27 samples as `#FAFAFA` (off) and `#101216` (on). — `pages/instance/item_toggle.slint:25` — fix: `background: root.checked ? #101216FF : #FAFAFAFF;`.
- [P3] Off-track colour is a little light vs mockup (`#60636B` at the right edge). — `pages/instance/item_toggle.slint:24` — fix: `#4A4D55FF` → `#55585FFF` (optional).

## Saves (shot 19, mockups 31, 32, 33, 34)
- Verified OK: header button (1242–1438 × 357–406), row buttons (1214–1380 × 473–522) and row pitch 144 match mockups 31–34.
- [P2] Tab underline is the full tab box width (84 / 122 / 84 / 90 px) instead of the label width. Mockup 31 underline is 66 px under "Worlds" and mockup 32 is 118 px under "Screenshots". — `pages/instance_more/saves.slint:42` (`width: parent.width`) and `:31-34` widths — fix: set the tab `w` values to Worlds `66px`, Screenshots `118px`, Servers `66px`, Backups `78px`, and make the underline `width: tab.w` (or use the `w` from the tab record).
- [P3] Servers and Backups labels are 3 and 2 px right of mockup 31 (shot 19 at 389 / 496 vs mockup 386 / 494). — `pages/instance_more/saves.slint:33-34` — fix: Servers `x: 293px`, Backups `x: 402px`.
- [P2] Empty-state icon tile `#18212630` is nearly invisible. The glyph is only 28 px, so the empty state reads as a stray character. — `pages/instance_more/saves.slint:75-78` — fix: tile background `#18212699`, 1px border `#FFFFFF24`, and use `Icons.folder` (Worlds), `Icons.image` (Screenshots), `Icons.server` (Servers), `Icons.database` (Backups) at 28×28 in `Tokens.accent`. Centre the whole block vertically in the 430 px area.
- [P3] Row menu dots "⋮" sit about 4 px low. Mockup dot centre is y 493, code centre is 497. — `pages/instance_more/saves.slint:108-111` — fix: `y: 41px` on the text and the TouchArea (height 49 unchanged), or use `Icons.ellipsis`.

## Diagnostics (shot 20, mockups 35, 50)
- Verified OK: summary buttons (1005–1221 and 1241–1438 × 391–440), Warnings and Ignored tabs (x 125 and 278, underline 125–239), finding rows and buttons (y 649 / 768, x 125 / 337) match mockup 35.
- [P2] "Check history" tab is missing. Mockups 35 and 50 both show it at x≈411 abs (x 325 in card coords). — `pages/instance_more/diagnostics.slint:48-55` — fix: add a third tab after line 55: `Text { x: 325px; y: 25px; width: 150px; height: 48px; text: "Check history"; color: MoreStyle.muted; font-size: 20px; vertical-alignment: center; }` plus a `TouchArea { x: 325px; y: 25px; width: 150px; height: 51px; clicked => { root.check-history(); } }` (new callback).
- [P3] Mockup 50 (Ignored view) has no summary card and the panel ends at y 669, while mockup 35 keeps the summary card and the panel ends at 905. Code always draws the summary card and a fixed 387 px warnings card. — `pages/instance_more/diagnostics.slint:25-44` and `:46` — fix: confirm which mockup is canonical. If mockup 50 is right, hide the summary card when `show-ignored` is true and size the card to content. Otherwise leave as is. Logged as a decision.
- [P3] "Last check / …" line sits about 6 px high vs mockup (code centre ≈433, mockup 437). — `pages/instance_more/diagnostics.slint:30` — fix: `y: 94px;`.
- [P3] Finding icon is the text glyph "▣" (or "⚒" when ignored). Mockups 35/50 use the item thumbnail. — `pages/instance_more/diagnostics.slint:78-81` — fix: show the mod thumbnail image when present, otherwise fall back to `Icons.triangle-exclamation-point` in `Tokens.accent`.

## Settings (shot 21, mockup 36)
- Verified OK: row labels and 84 px pitch, dividers, field and dropdown x (1221–1433), Cancel and Save buttons (1080–1224 and 1240–1432 × 905–954) match mockup 36. Field values are data-driven.
- [P2] Dropdown values are centred. Mockup 36 left-aligns "Automatic" and "Dark" at x≈1241 (box x +20). — `pages/instance_more/field.slint:64-74` (`horizontal-alignment: center` at line 71, `x: 12px` at line 65) — fix: `x: 20px; width: root.width - 56px; horizontal-alignment: left;`.
- [P2] Window-size second field is off-centre. Mockup "1280 × 720" puts 720 centred at box x≈136, code centres it at x≈162. — `pages/instance_more/settings.slint:68` (`x: 118px`) — fix: `x: 92px;` (keeps the 88 px width and the × at 94–118).
- [P2] Memory "MB" suffix splits the value from the unit. Mockup 36 shows "6144 MB" as one string centred in the box (centre x≈1327). Code pushes the value left (centre ≈1307) and pins "MB" to the right edge. — `pages/instance_more/field.slint:21` and `:39-47` — fix: when `suffix != ""` set the input to `x: 12px; width: root.width - 24px;` and keep the suffix as a separate Text placed by an overlay. Simplest option that matches the mockup: drop the suffix and show the unit inside the placeholder while focused, or render `root.text + " MB"` when unfocused.
- [P2] Field-box and dropdown colours differ from the instance pages. Settings uses `MoreStyle.control #292B30` and the content pages use `InstanceStyle.control #242831`. Panel radius is 20 here and 22 on the instance pages. — `pages/instance_more/style.slint:2`, `:4`, `:10` vs `pages/instance/style.slint:3`, `:5`, `:11` — fix: set `MoreStyle.control: #242831FF`, `MoreStyle.panel: #14161CE8`, `MoreStyle.panel-radius: 22px`.
- [P2] Dropdown chevron "⌄" is a glyph at x≈1416. Mockup chevron centre is x≈1407 (box-relative 186). — `pages/instance_more/field.slint:75-83` (`x: root.width - 24px`) — fix: `x: root.width - 33px;` (14 px wide, centre 186), or replace with `Icons.chevron-down` 14×14.
- [P3] "Delete instance" is not semibold. Mockup 36 uses weight 600. — `pages/instance_more/settings.slint:77` — fix: add `font-weight: 600;`.

## Mod information panel (static; no mockup in this brief, mockup 54 is the reference)
- [P3] Toggle right edge ends at x 1434, but the divider ends at 1437. Knob-on x is 24 here and 25 in `InstanceItemToggle`. — `pages/instance/mod_information.slint:17` (`x: 1300px`) and `:19` (`x: root.mod-enabled ? 24px : 3px`) — fix: `x: 1303px;` and knob `x: root.mod-enabled ? 25px : 3px;`.
- [P3] Value column ends 5 px short of the divider (1346 vs 1351). — `pages/instance/mod_information.slint:27` (`width: 657px`) — fix: `width: 662px;`.
- [P2] "Remove mod" is bare text with a TouchArea, no button, no hover state and no focus. It is inconsistent with "Open folder" beside it. — `pages/instance/mod_information.slint:33-34` — fix: replace with `InstanceActionButton { x: 1193px; y: 403px; width: 153px; height: 48px; label: "Remove mod"; danger: true; disabled: root.mod-state != "ready"; clicked => { root.remove-mod(); } }` and import it.

## Files to change
- `crates/vx-ui-slint/ui/app.slint` (lines 74–80 and 93–100: nest `InstanceMorePage` in `InstancePage`, make the InstancePage visible for all instance tabs)
- `crates/vx-ui-slint/ui/pages/instance.slint` (tab font and x at 120/123; container at 195–200; Launch 117; back 85; cover 99; mod-info height 162)
- `crates/vx-ui-slint/ui/pages/instance/content.slint` (tab x 47; overlay move and geometry 82–90; row icons 109/111/113; title 106)
- `crates/vx-ui-slint/ui/pages/instance/item_toggle.slint` (knob colour 25; track 24)
- `crates/vx-ui-slint/ui/pages/instance/overview.slint` (value x 34; warning icon 21)
- `crates/vx-ui-slint/ui/pages/instance/mod_information.slint` (toggle 17/19; value width 27; remove button 33–34; open folder 29–31)
- `crates/vx-ui-slint/ui/pages/instance/style.slint` (token reference for the unified colours and radius)
- `crates/vx-ui-slint/ui/pages/instance_more.slint` (child coordinates 52, 62, 73 → 0,0)
- `crates/vx-ui-slint/ui/pages/instance_more/saves.slint` (tab x and underline 31–34/42; empty-state tile 75–78; menu dots 108–111)
- `crates/vx-ui-slint/ui/pages/instance_more/diagnostics.slint` (Check history tab 48–55; last-check 30; finding icon 78–81; summary/layout 25–46)
- `crates/vx-ui-slint/ui/pages/instance_more/settings.slint` (height-input x 68; delete weight 77)
- `crates/vx-ui-slint/ui/pages/instance_more/field.slint` (dropdown text 64–74; chevron 75–83; field suffix 21 and 39–47)
- `crates/vx-ui-slint/ui/pages/instance_more/style.slint` (control, panel and radius tokens 2, 4, 10)
- `crates/vx-ui-slint/ui/pages/instance/dropdown.slint` (chevron "▾" at 25–29 → `Icons.chevron-down`, optional)

Icons for all the glyph swaps come from `crates/vx-ui-slint/ui/icons/icons.slint` (folder, info, trash, ellipsis, chevron-down, arrow-left, play, triangle-exclamation-point, server, database, image all exist).
