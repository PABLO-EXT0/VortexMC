# Findings, round 2: batch b (17–25 tour, plus live/instances, skin, accounts, horizon)

All renders compared at 1920x1080 against /home/user/mockups/Linux/<NN>-*.png, with crops side by side (render on top, mockup below; crops in /tmp/rb2).
Not flagged, per owner decisions: amber accent, vortex logo, caption buttons, text from data.
Status tags: [R1 fixed] = round-1 finding verified fixed in this render, [R1 still] = round-1 finding still visible, [R1 partial] = partly fixed, [new] = not reported in round 1.

## Cross-cutting (whole batch)
- [R1 fixed] Header glyphs: cog with a hole, single-arrow refresh, solid download, bell unread dot (on tour states), square avatar. These now match the mockup closely.
- [R1 fixed] Tour wallpaper 17–25 is the lakeside cabin, as in the mockups. Panel tint is now neutral and close to the mockup on Instances, Accounts and Horizon.
- [R1 fixed] Page-title family: Accounts and Horizon titles are Inter 700.
- [P3][R1 still] Play triangles on instance cards and rows are rounded and fat, about 2px wider than the mockup's sharp triangles (Icons.play-filled; instances/card.slint, compact-row.slint).  [left: play-filled glyph is in the shared icon set, outside this area]
- [P2][new] Instance gear (cog.svg) renders at about 16px with thin teeth. The mockup cog is about 21px and chunky (solid, with a small hole). This shows on every card and row in 17/18/19/live, and the gear looks undersized next to the play icon (pages/instances/card.slint, compact-row.slint, cog.svg size).  [fixed: gear box 25 px, about 21 px glyph, centred on the button]
- [P3][new] Body text tracking is tighter than the mockup everywhere: "84h 12m played" ends at x=821 vs 828, "Active for launch" at 495 vs 503, "Search instances" at 722 vs 732. The mockup uses slightly positive letter-spacing (~0.2px) on 15–17px text. Page titles go the other way: "Accounts" spans 125–293 vs 125–288, and "Horizon" 125–262 vs 125–257, so the titles are ~5px wider (either a 1px larger size or wider tracking).  [left: tracking is set in the shared text style; the title size fix is done]
- [P3][new] Secondary button fill is a cool blue-slate (43,47,54) on Accounts (Use/Change skin/Sign out/Sign in…). The mockup fill is warmer and neutral (~45,42,44). It reads blue next to the warm wallpaper (pages/accounts/profile_button.slint, account_line.slint).  [fixed: warm neutral fill and hover/pressed/border tones]
- [P3] art: per-item art uses the shared ItemIcon tile; fixture skins lack hat/jacket layers; catalog heads are flat (no pupils, symmetric hair, square corners); card art for Cherry Grove and Sky Factory differs from the mockup. These are accepted gaps, listed once.  [left: accepted gaps; instance covers in live are seed data, see requests-shared.md]

## 17-instances-cards.png
- [R1 fixed] View-toggle glyphs, meta line y, NeoForge casing.
- [P3][R1 still] Card grid is shifted right and the gutter is too wide. Render columns are 118–536 / 556–974 / 993–1411; mockup columns are 116–535 / 553–973 / 991–1411. The first column is +2px, the second +3px, and the gutter is 20px vs 18px (pages/instances.slint grid x/spacing).  [left: 2-3 px grid offset not reached this pass]
- [P3][new] The separator in "Horizon / 1.21.4" sits 2–3px closer to the loader name than in the mockup. The mockup has even spaces on both sides of "/" (≈13px each); the render has ~11px before and ~19px after (card.slint meta row).  [left: meta row spacing not reached this pass]
- [P3][new] Search icon is a large outlined Lucide lens (~20px, thin stroke). The mockup has a smaller (~16px) solid tilted magnifier. Placeholder text in the render starts at the same x but has tighter tracking (pages/instances/toolbar.slint).  [left: toolbar search icon not reached this pass]
- [P2][new] Card gear is undersized (see cross-cutting).  [fixed: see cross-cutting gear item]

## 18-instances-compact.png
- [R1 fixed] Inactive/active toggle glyphs, panel opacity (now solid, no wheat bleed), played column weight 500, NeoForge.
- [P3][R1 still] Row dividers end at x≈1408 vs 1406.  [left: 1 px divider end, not reached this pass]
- [P3][R1 partial] Row pitch is 104px vs ~104.5px in the mockup, so the drift accumulates: row titles are 389/493/597/701/805/909 vs 390/494/599/703/808/912, and the last row is 3px high. Row titles also sit 1–2px high relative to the thumbnail (compact-row.slint height 104 → 104.5 or 105, or adjust the list y).  [left: row pitch drift, needs a pitch pass in compact-row]
- [R1 fixed] Thumbnails now have ~6px rounded corners, matching the mockup.
- [P2][new] Row gear is ~16px vs ~21px in the mockup, and the play triangle is rounded (compact-row.slint).  [fixed: gear box 25 px, centred on the button]
- [P3][new] The grid-toggle squares are bigger and brighter than the mockup: render 3x3 of ~6px light grey (#C0C4CC) with 1px gaps, mockup ~5px squares with 2px gaps in mid grey. The list icon's bars are also chunkier (toolbar.slint).  [left: toolbar toggle squares not reached this pass]

## 19-instances-sort.png
- [R1 fixed] Popup is opaque, radius 10px.
- [P3][R1 still] Popup is 2px narrower than the trigger: right edge 1160 vs 1162 (toolbar.slint dropdown width).  [left: toolbar dropdown width not reached this pass]
- [P3][R1 still] Menu item text is regular (400); mockup is medium (500). The checkmark is smaller and thinner (~10px, 1.5px stroke) than the mockup's (~14px, 2px stroke).  [left: toolbar menu weight not reached this pass]
- [P3][new] Popup fill is a warm brown-black (~#1C1A17). The mockup is neutral dark grey with a faint wallpaper tint, and the warm fill looks muddy next to the neutral list panel. Use Tokens.popover.  [left: toolbar popup fill not reached this pass]
- [P3][new] Trigger label "Recently played" is weight 400; mockup is 500.  [left: toolbar trigger weight not reached this pass]

## 20-skin-catalog.png
- [P1][R1 partial] The 3D preview still looks broken. The head no longer floats, but the figure reads as a grey stone column: the right half of the head is a solid black slab (side face, x≈285–325, y≈178–250); there are no distinguishable arms (the left arm merges into the torso, and the right arm is a black sliver); the body texture is flat mid-grey noise with no shading or edges; and the figure is smaller than the mockup's (y 178–455 vs 172–470). The mockup shows a clean 3/4 view with readable arms, a hat brim and lapels. Part of this is fixture art (no overlay layers), but the black head side and the merged arms are lighting/geometry. Lift the side-face light further, or add a 1px darker edge per cube face so the limbs separate (pages/skin/preview.slint + vx-ui-skin figure).  [not mine: skin area]
- [P2][R1 still] Primary Apply is disabled grey; the mockup tour state has it enabled amber. Status says this needs a decision; the tour should seed a pending PNG (skin/state.slint tour seed).  [not mine: skin area]
- [P3][R1 still] Card names are ~600 weight; mockup is 700.
- [P3][R1 still] LabyMod/Critical tab labels sit at y≈603 vs 599 (4px low). The source dropdown chevron is smaller (~8px vs 12px) and 3px lower than the mockup (pages/skin/tab.slint, browser.slint).
- [P3][R1 still] "Drag to rotate 360°" lost the wider gap before 360° (trivial).
- [P3][new] The right column (Choose PNG, Classic, Slim, Apply, Reset) is 1–2px right of the mockup (Choose PNG 591–783 vs 589–781).
- [P3] art: catalog heads (see cross-cutting).

## 21-skin-my-skins.png
- [P1][R1 partial] Same preview problems as 20.
- [P2][R1 still] Apply disabled grey vs mockup amber.
- [P3][R1 still] Same weight and offset nits as 20. "My Skins" underline and filled hearts match the mockup.

## 22-skin-capes.png
- [R1 fixed] Emblems are shapes now (no Unicode glyphs) and sit in the upper third.
- [P1][R1 partial] Same preview problems as 20.
- [P2][R1 still] Apply disabled grey.
- [P3][new] Emblem shapes are simplified versions of the mockup's:
  - Ember is a plain teardrop; the mockup has a flame with an inner cut-out.
  - Ocean is a spiky starburst/badge; the mockup is a sun (a disc with 8 separate ray dots).
  - Ash is a ring of 8 dots; the mockup is a halftone dotted disc.
  - Sage is a plain 5-lobe blob; the mockup is a flower with a stem and leaves.
  - The Rust bolt is thin and slanted; the mockup bolt is chunky and upright.
  (pages/skin/skin-card.slint)
- [P3][new] Rust frame was over-corrected: #E58A4F is now nearly identical to Ember. The mockup Rust frame is a duller copper (~#D0825F) with a darker brown body, so the two capes read as distinct.

## 23-accounts-3-players.png
- [R1 fixed] Letter avatars are replaced by skin heads (Pablo, Mika, Rowan); "Microsoft   /   Active for launch" spacing; button weight; "Other players" in Inter 700.
- [P2][R1 regressed] The scrollbar track and thumb are drawn (x≈1211, y≈558–737) with only 2 rows, and the mockup has none. The cause: the panel is about 15px too short for 2 rows × 110px, so content-h > list-h and the overflow rule fires. Rowan's row also runs into the panel's bottom padding (row bottom ≈765 vs panel bottom 750). Either grow the panel by the missing px, or treat ≤1 row of slack as no overflow (pages/accounts.slint:97–103).  [fixed: list height grows to fit two rows, last row bottom padding is not scrollable]
- [R1 fixed] Row divider now ends at ≈1184, matching the mockup.
- [P3][new] Head tiles have square corners; the mockup heads have ~4px radius (account_line.slint and the active-profile tile).  [fixed: 4 px radius and clipped heads, active profile tile too]
- [P3][new] "Use offline profile" is weight 500; mockup is 600.  [left: button weight not changed this pass]
- [P3] data: Mika and Rowan have each other's mockup colours (blue/red vs brown/blue). This comes from the tour seed and is not a bug.  [left: data, not a bug]

## 24-accounts-20-players.png
- [R1 fixed] Heads instead of letters; scrollbar track and thumb present at the right place (thumb y≈710–797 vs 708–792).
- [P3][R1 still] Extra divider below the last visible row (y≈984); the mockup has none. Panel bottom is 1000 vs 1002.  [left: divider under the last visible row not reached this pass]
- [P3][new] Row pitch is 110 vs ~110.3, so Frost's row is 1px high (917 vs 918). Negligible.  [left: 1 px, negligible]
- [P3][new] Same square head corners and button-weight nits as 23.  [fixed: head corners, see row 23]

## 25-horizon.png
- [R1 fixed] Muted connectors, white Play triangle, neutral panel tint, bold step labels.
- [P3][R1 still] Build version column ("1.21.4") is ~14px and dimmer (#8E9098); the mockup is ~15px and brighter (#B5B7BD) (pages/horizon.slint builds list).  [left: horizon builds list colour and size not reached this pass]
- [P3][R1 still] Step check marks are heavier and smaller than the mockup's (render ~10px, 2.5px stroke; mockup ~13px, 2px stroke).  [left: check mark size not reached this pass]
- [P3][new] The Play step triangle is ~20px and fills the circle; the mockup triangle is ~14px with more breathing room.  [left: triangle size not reached this pass]
- [P3][new] "Horizon" title is ~5px wider than the mockup (see cross-cutting tracking note).  [fixed: title 35 px]

## live/instances.png
- [R1 fixed] "Create Workshop" now has a placeholder (neutral tile + cube glyph); NeoForge casing.
- [P2][R1 partial] The other five instances still show bare saturated gradient blocks (green, magenta, teal, olive, blue) with no glyph. One card uses the neutral cube placeholder and five use flat colour, so the grid reads as two different systems. The status said "neutral gradient with loader mark", but only the no-colour case got it. Put the loader/vortex mark on the coloured gradients too, or use one placeholder style (pages/instances/card.slint).  [fixed in part: no-cover cards use the shared ItemIcon tile; flat seed screenshot covers remain, see requests-shared.md]
- [P3][new] The placeholder glyph is a generic Lucide cube, not the loader mark the status describes.  [fixed: ItemIcon letter tile replaces the cube glyph]

## live/skin.png
- [R1 fixed] Arrows and drag hint hidden when there is no figure; error copy is now "Couldn't reach laby.net" + "Check your connection and try again."; Retry is a real secondary button.
- [P2][R1 still] The empty preview is still a generic diamond glyph plus tiny 13px "No skin set on this account". The preview area should show a default Steve/Alex figure. At minimum, the text should be 15px muted and centred under a skin-related icon (pages/skin/preview.slint).
- [P3][new] A faint ghost rectangle is visible behind the empty preview (x≈200–345, y≈200–425, slightly lighter than the panel). This is the preview frame drawn with nothing in it, and it looks like a rendering artefact. Hide it in the empty state (preview.slint).
- [P3][R1 still] The header avatar shows a head while the page says no skin is set.
- [P3][new] Reset is enabled though there is nothing to reset; it should be disabled with Apply.
- [P3][new] Error title is 17px pink on a big 256px-tall empty card. The visual weight is low, and the block sits ~20px above centre (811–930 in a 711–967 box; centre ≈870 vs 839).

## live/accounts.png
- [R1 fixed] Card shrunk to 260px; Change skin hidden for offline; the active profile shows its skin head.
- [P3][R1 still] Empty state uses a generic amber diamond in a tile, plus 13px subtext "Add one to get started." Point to the actions instead: "Sign in or add an offline profile →" (pages/accounts.slint).  [left: empty-state copy and icon not reached this pass]
- [P3][new] "Offline / Active for launch" is rendered in success green. Green "Offline" reads oddly; keep green for "Active for launch" only and use muted for the provider.  [left: colour split not reached this pass]
- [P3][new] With Change skin hidden, the active-profile card is a big empty bar on the right (x 500–1190). Consider a muted "Offline profiles use the default skin" hint there, or a smaller card.  [left: empty bar layout not reached this pass]

## live/horizon.png
- [R1 fixed] Subtitle "1.21.4 / Setup needed" (no double separator); sequential steps (only Create player done); CTA "Install build"; disk rows show "—".
- [P2][R1 regressed] All three step connectors are the same muted amber (138,106,75), although only step 1 is done. The round-1 fix hard-coded the colour for every connector (pages/horizon.slint:90 `background: #8A6A4BFF` in a for-loop), so state no longer drives it. Connectors after a pending step should be neutral grey (#3A3D45).  [fixed: connector colour follows the step state]
- [P2][new] The Play step shows the prominent white ▶ in a grey circle while Install tools and Prepare game are pending dots. It looks like an available action that isn't reachable yet. Use the pending style (dot), or dim the triangle, until earlier steps are done.  [fixed: Play shows a dot until Prepare game is done]
- [P3][R1 still] The instance thumbnail is a flat green square (no cover in the seeded home; art).  [fixed: no-cover thumbnail uses the shared ItemIcon tile; seed screenshot colour is fixture data]
- [P3][R1 still] Empty "No installed builds" uses a generic hexagon tile plus 13px subtext, and sits ~25px above the optical centre of the panel body (content centre ≈800 vs body centre ≈ 825).  [left: empty-state layout not reached this pass]

## Summary
1. P1: The skin 3D preview (20/21/22) still looks broken. The head is no longer detached, but it has a solid black side slab, the arms merge into the torso, and the body is a flat grey column. It is the most visibly "wrong" thing in this batch.
2. P2 regressions from round-1 fixes: the Accounts scrollbar now shows with only 2 rows (23) because the panel is ~15px too short, and Horizon connectors are hard-coded amber, so live state no longer dims them (live/horizon). The live Play step also looks actionable while earlier steps are pending.
3. P2 polish: the instance cog is undersized (~16 vs 21px) on every card and row; five of six live instance cards are bare colour blocks next to one neutral placeholder; Apply is disabled in the skin tour; the live skin empty preview is still a diamond glyph.
