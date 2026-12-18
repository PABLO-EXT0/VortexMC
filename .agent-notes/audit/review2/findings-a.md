# Review 2, batch "a": Home tour 01–07, Discover tour 09–16, live/home, live/discover

Method: each render was compared with its Linux mockup at full size and in 1.0–1.8× side-by-side crops (render on top, mockup below).

## Round-1 findings: status in these renders

| Round-1 finding | Now |
|---|---|
| [P1] Popups see-through (04 picker, 10–15 menus) | **FIXED.** Verified 04, 10, 11, 12, 13, 14, 15: nothing behind is legible. |
| [P1] Hero skin flat 2D, no 3D/hat (01–07) | **NOT FIXED.** Still a front-on flat slab (see 01). | [left: hero figure block (hero.slint) belongs to the skin agent]
| [P2] Hero shadow is a detached hard pill | **NOT FIXED.** The pill is still visible at x 131–259, y 430–442 (see 01). | [left: hero figure block (hero.slint) belongs to the skin agent]
| [P1] live/home skin hole | **PARTLY FIXED.** A placeholder now fills the hole, but it reads as an empty card (see live/home). | [left: skin agent owns the hero placeholder]
| [P1] live/home "Offline" with a green dot | **FIXED.** Dot and text are now grey. |
| [P2] Header underline too short | **FIXED.** Home 277→333, Discover 383→467. |
| [P2] Active tab not bold | **FIXED.** |
| [P2] Wordmark weight and width | **FIXED.** 95→212. |
| [P3] Gear glyph blobby | **FIXED** (now a cog). Size issue remains (see header). |
| [P3] Bell unread dot missing in tours | **FIXED.** Present in every tour state, accent-coloured in 02 and 03. |
| [P2] 07 maximize glyph | **FIXED.** The restore glyph shows. |
| [P2] "Recently played" font | **FIXED.** Inter bold, 87→290. |
| [P3] "Hello, Pablo" size and position | **FIXED.** |
| [P2] 05 download rows generic glyph | Accepted art gap. Letter tiles now (see the shared art note). |
| [P2] 05/06 panel translucency | **FIXED.** Opaque. |
| [P3] 05/06 extra divider after the last row | **FIXED.** |
| [P3] 05 "Pause all" / title weight | Mostly fixed. "Pause all" is now slightly heavier than the mockup (P3). |
| [P3] 06 notification titles wider and lighter | **NOT FIXED.** "Sodium finished downloading" ends at x≈1411 vs 1397. | [left: pages/panels/notifications.slint is outside home-discover]
| [P3] 04 picker row weight 400 vs 500, rows 1px low, thin check | **NOT FIXED.** | [fixed: weight 500 and row pitch; check glyph left, see the 04 entry]
| [P2] Discover wallpaper zoomed and pixelated | **FIXED.** Lakeside cottage, sharp, in 09–16 and live/discover. |
| [P2] Discover title font | **FIXED.** Inter 700, 125→271. The mockup is 125→274 and about 2px lower: P3. |
| [P3] Discover meta-line spacing | **PARTLY FIXED.** The dot still has about 8px each side vs about 12px, and the category text is darker than the mockup's. | [fixed: dot spacing and grey]
| [P3] Install "+" glyph | **PARTLY FIXED.** The "+" is still thin and sits on the text's centre line; the mockup "+" is heavier and about 2px higher. | [left: shared icon set (Icons.plus), see requests-shared.md]
| [P3] Filter dropdown value weight 400 vs 500, chevron x | **NOT FIXED** (see 09). | [fixed: weight 500, chevron x and y]
| [P3] Toggle off track colour | **FIXED.** Cool grey. |
| [P3] Field fill and border | **NOT FIXED.** See 09 (the panel is now flat opaque, the mockup is warm glass). | [left: Tokens.panel is shared; see requests-shared.md]
| [P3] Nature’s Compass apostrophe | **FIXED.** |
| [P3] 10–15 open trigger shows an amber border and an up chevron | **UNCHANGED** (deliberate enhancement). Listed again as P3. | [left: deliberate enhancement, kept]
| [P3] Rail cards 3–5 are 1–2px right | **NOT FIXED.** Cards still start at 951/1252/1554 vs 949/1250/1552. | [fixed: compact cards 1px narrower; edges within 1px of the mockup]
| [P3] Card subtitles | **FIXED.** 17px. |
| [P3] Selected card art (sunset cabin vs forest railway) | **NOT FIXED** (tour fixture). | [left: tour fixture art, not a layout bug]
| [P3] Carousel pill glyphs | **NOT FIXED** (see 01). | [fixed: chevrons 4px up, filled picture glyph]
| [P2] live/home flat gradient card slabs | **NOT FIXED.** | [fixed: cards without cover show the blurred wallpaper; the seed's flat screenshots still show, see requests-shared.md]
| [P2] live/discover empty or initial state | **NOT FIXED.** | [fixed: Couldn't reach + Retry, true empty and Clear filters split]
| [P3] live/discover "Choose instance" uses full-white ink | **NOT FIXED.** | [fixed: muted placeholder]
| [P3] live/discover defaults 1.21.1 / Fabric with no instance | **NOT FIXED.** | [left: mockup 09 fixture relies on the defaults; needs an Any option]

## Shared (every render in this batch)
- [P3] art: rail, download, notification and Discover result items all use the shared ItemIcon letter tile (B/C/S/W…), not per-item art. This is an accepted gap. Noted once.
- [P3] Header utility icons are about 15–20% smaller than the mockup's. The gear is about 19px wide vs about 23px; the refresh, download and bell glyphs are smaller and thinner too. Their centres sit at y≈43 vs y≈40 in the mockup, so the icon row is about 3px low → use 22–24px glyphs and shift them up about 3px (chrome/header.slint).
- [P3] The header avatar is a flat dark square with two eye pixels. The mockup's head shows a hat/hair band on top. This follows from the fixture skin having no hat layer (accepted art); noted once.
- [P3] Popover surface tint: `Tokens.popover` is #1A1814, a warm brown-black, so the instance picker (04), the Downloads/Notifications panels (05/06) and every Discover filter menu (10–15) look brownish. The mockup popovers are a cool slate (~#1C1F25) with a faint light gradient. The warm menu also clashes with the cool filter panel it hangs from → use a cool neutral popover colour (crates/vx-ui-slint/ui/tokens.slint:18; also pages/home/instance_picker.slint:20 hard-codes #1A1814FF). [fixed for Home picker and Discover menus (Tokens.popover); shared token value left as it is]

## 01-home-bookshelf.png
- [P1] Hero skin: still a flat, front-on 2D slab. The head is the same width as the torso, with no side faces, no 3/4 turn and no lighting, so the figure reads as a cut-out. The mockup shows an angled 3/4 figure with the side of the body visible, lit edges and a hat. The figure is also about 45px shorter than the mockup's (render y 197→446, about 250px; mockup 175→470, about 295px) and about 15px further right → render the 3D pose at the mockup's angle and fill the 295px box (pages/home/hero.slint:14; skin pipeline vx-ui-skin; home passes dpr 1.0, per status-skin.md). The fixture skin has no hat/jacket layers (accepted art), but the flat pose is not art.
- [P2] Shadow under the skin: still a hard, grey, rounded pill bar (x 131→259, y 430→442) that is wider than the feet, with the legs drawn on top of it. It reads as a UI scrollbar, not a shadow; the drop-shadow blur does not soften the 40%-black fill. The mockup has a soft feathered ellipse with no visible edge → draw a radial-gradient ellipse (transparent at the edge), or set the fill to transparent and keep only the drop-shadow, about 90px wide, centred under the feet (pages/home/hero.slint:22-25).
- [P3] Selected card art: sunset cabin vs the mockup's forest cliffs with a railway (tour fixture). Dark pixel leaves from the art's top-left corner reach x≈310 over the sky. That is in the art, not wallpaper bleed, but it looks messy next to the SELECTED badge.
- [P3] Selected card: "Northstar" sits about 3px low (cap top y≈791 vs 788). The meta line "Horizon / 1.21.4 · 12 min ago" is about 1px larger and lower (ends at x 409 vs 406) (pages/home/instance_card.slint). [fixed: 3px up; meta line 18.8px and 1px up]
- [P3] Launch play triangle: larger (about 20px vs 16px) and vertically centred. The mockup's triangle is smaller and sits about 2px high, optically. Minor. [left: minor, the glyph shares the button label]
- [P3] Rail cards 3–5 are still 2px right of the mockup (951/1252/1554 vs 949/1250/1552); the card gap is 23px vs 21px (pages/home/recent_rail.slint).
- [P3] Small-card art crop differs slightly: Better Adventures is zoomed in more and the arch is cut higher (image-fit/crop alignment; pages/home/instance_card.slint). [left: crop of the fixture art]
- [P3] Carousel pill: the chevrons sit at y≈545 vs 541 (4px low), and the picture glyph is an outline where the mockup's is filled (pages/home/recent_rail.slint or the carousel control; filled icons exist as icons/*-filled.svg). [fixed: 4px up; picture glyph filled]

## 02-home-cherry-dusk.png
- Same as 01: flat skin [P1], pill shadow [P2], rail offset, selected-card art. The accent (pink Launch button, SELECTED text, underline, bell dot) correctly follows the wallpaper.
- [P2] Hero skin contrast: the flat dark figure is almost lost against the cherry-tree trunk. Without side lighting or rim light it is close to invisible here, while the mockup's lit 3/4 figure stays readable (part of the 01 P1).

## 03-home-aurora.png
- Same as 01/02. The teal accent follows the wallpaper correctly.
- [P3] The skin's flat dark slab sits over the snowy trees and still has low contrast (part of the 01 P1).

## 04-home-choose-instance.png
- FIXED: the popup is opaque and nothing behind it is legible.
- [P3] Row labels ("Cherry Grove"…"Create Workshop") are regular (400) weight in a greyish ink (~#D8D8D8). The mockup uses medium (500) weight in near-white, so the list reads weaker than the mockup → 500 weight, Tokens.ink (pages/home/instance_picker.slint). [fixed: weight 500, Tokens.ink]
- [P3] Rows sit about 1px lower than the mockup (Northstar y 495 vs 494, Create Workshop 730 vs 728, so the drift is about 2px by the last row) → the row pitch is about 0.3px too tall (pages/home/instance_picker.slint). [fixed: 46.7px pitch]
- [P3] The selected check is thinner and smaller than the mockup's (about 12px with a 1.5px stroke vs about 16px with a 2px stroke). [left: check glyph is a text character; needs an icon, shared]
- [P3] The popup surface is flat warm black. The mockup has a soft vertical gradient with a cooler tint (see the shared popover note). [fixed: picker uses Tokens.popover]

## 05-downloads.png
- FIXED: opaque panel, no trailing divider.
- [P3] art: letter tiles instead of item art (accepted gap). [left: accepted gap, shared ItemIcon]
- [P3] Size lines ("182 MB of 260 MB") are greyer and about 1px larger than the mockup's, which uses a lighter near-white muted ink (pages/panels/downloads.slint). [left: pages/panels is outside home-discover]
- [P3] "Pause all" is now a bit heavier (600) than the mockup's (500) (pages/panels/downloads.slint). [left: pages/panels is outside home-discover]
- [P3] The panel fill is warm brown-black; the mockup's is cool slate with a gradient (shared popover note). [left: pages/panels is outside home-discover]

## 06-notifications.png
- FIXED: opaque panel, no trailing divider.
- [P3] Row titles are still wider than the mockup's ("Sodium finished downloading" ends at x≈1411 vs 1397, about 1px bigger). The mockup is 600 at about 18px; the render looks like 500 at 19px → match the size, 18px/600 (pages/panels/notifications.slint). [left: pages/panels is outside home-discover]
- [P3] "Mark all read" is about 2px further left of the panel edge than the mockup's (ends at 1510 vs 1512). Minor. [left: pages/panels is outside home-discover]
- [P3] art: letter tiles; the panel tint is warm (shared notes). [left: pages/panels is outside home-discover]

## 07-home-maximized.png
- FIXED: the caption shows the restore glyph.
- Otherwise identical to 01 (P1 flat skin, P2 pill shadow, P3 rail offset and art). [left: see 01]

## 09-discover.png
- FIXED: sharp lakeside wallpaper, Inter title, opaque panels, cool toggle track.
- [P3] Filter panel surface: the render is a flat, near-opaque cool black. The mockup panel is warm glass: the sunset glow shows through on the right (brownish ~#2A2422 near x 1400) and it has a subtle top-to-bottom gradient. The render looks flatter and heavier than the design (pages/discover/style.slint or Tokens.panel). [left: Tokens.panel is shared, see requests-shared.md]
- [P3] Dropdown values ("Mods", "Fabric", "1.21.1", "All categories", "CurseForge", "Relevance", "Better Adventures") are still regular (400); the mockup uses medium (500) → 500 (pages/discover/filter_panel.slint). [fixed: weight 500]
- [P3] Dropdown chevrons sit about 3–4px right (x≈1454 vs 1450 for Sort by; 325 vs 321 for Content) and about 4px low: centred at y≈302, while the mockup's chevrons sit at about 298, above centre (pages/discover/filter_panel.slint). [fixed: 4px left and 4px up]
- [P3] Search magnifier: a thin outline circle in the render vs the mockup's bolder glyph with a thicker handle (icons/icons.slint). [left: shared icon, see requests-shared.md]
- [P3] "Discover" title is about 2px high (baseline about 199 vs 201) and about 3px narrower. [fixed: 2px down]
- [P3] Meta line ("Performance · 2h ago"): the dot still has about 8px of space each side vs about 12px in the mockup, and the category word is darker grey (~#8E9096) than the mockup's lighter grey (~#B8BCC4). The meta reads as disabled (pages/discover/result_card.slint). [fixed: three-space dot gap, lighter grey]
- [P3] Install button: the "+" is still a thin 1.5px stroke centred on the label's centre line. The mockup's "+" is a 2px stroke, about 14px, sitting about 2px above centre (pages/discover/result_card.slint). [left: shared icon, see requests-shared.md]
- [P3] art: letter tiles. Cloth Config and Continuity both get the same green "C", so adjacent rows look duplicated (accepted gap; the fallback colour could hash the full id, not the initial). [left: shared ItemIcon palette, see requests-shared.md]

## 10-discover-content.png
- FIXED: the menu is opaque; "Show incompatible", the toggle and the rows behind it no longer show through.
- [P3] The open trigger has an amber 1px border and an up chevron. The mockup keeps the closed style (no border, down chevron) while the menu is open. This is a deliberate enhancement, but it differs from the mockup (pages/discover/filter_panel.slint). [left: deliberate enhancement, kept]
- [P3] Menu options are regular (400) and slightly grey; the mockup uses medium (500) near-white. The rows are about 1px low (pages/discover/filter_menu.slint). [fixed: weight 500, near-white, 47.4px pitch]
- [P3] The menu fill is warm brown-black (Tokens.popover #1A1814) against the cool filter panel; the mockup menu is cool slate. The brown is noticeable here because the menu sits right on the cool panel. [fixed: menu uses Tokens.popover, which is now cool #1A1B1F]
- Plus the 09 P3 items.

## 11-discover-loader.png
- FIXED: opaque, no ghost "Install".
- [P3] Same as 10: open-trigger styling, option weight 400, warm menu tint. The check sits about 2px higher than the mockup's.

## 12-discover-minecraft.png
- FIXED: opaque; "Iris Shaders" no longer legible behind it.
- [P3] Same as 10 (trigger, weight, tint).

## 13-discover-category.png
- FIXED: opaque; no ghost Install buttons.
- [P3] Same as 10. The menu bottom edge ends about 3px above the mockup's (the item pitch is slightly short over 8 rows).

## 14-discover-source.png
- FIXED: opaque.
- [P3] Same as 10 (trigger border, weight, tint). The geometry matches the mockup.

## 15-discover-sort-by.png
- FIXED: opaque; no "Install" or "…ible with Better Adventures" behind the menu.
- [P3] Same as 10.

## 16-discover-horizon.png
- FIXED: sharp wallpaper; fonts as in 09.
- [P3] art: letter tiles. Eight of the fifteen tiles are the same muddy brown (T, L, Z, B, H, F, B, N), so the Horizon grid looks monotone and machine-made. The mockup is very colourful. Widen the fallback palette or hash the full id (controls/item_icon.slint). [left: shared ItemIcon palette, see requests-shared.md]
- Plus the 09 P3 items (value weight, chevrons, meta grey, "+" glyph).

## live/home.png
- FIXED: Offline now has a grey dot and dimmed text.
- [P2] Skin placeholder: a 165×295 dim rounded card (border #FFFFFF1A) with a generic outline "user" icon. It reads as an empty upload slot or a broken image, not a launcher with a player in it, and it competes with the greeting. The mockup always shows a figure → render a default Steve/Alex skin through the normal 3D path when no skin is cached, and keep the card only as a loading state (pages/home/hero.slint:15-19). [left: skin agent owns the hero placeholder]
- [P2] Card fallbacks: still flat single-hue gradient slabs (teal, magenta, cyan, mustard, blue). The mustard Sky Factory card is especially muddy. Next to the photographic wallpaper they look like AI placeholder slabs → use a blurred crop of the wallpaper or loader art tinted per instance, as Instances does with its neutral gradient with loader mark (pages/home/instance_card.slint).
- [P2] The selected Northstar card is a flat teal slab, so the 300px-tall art area is empty. The SELECTED badge and title float on a plain colour (same root cause). [fixed: wallpaper fallback fills the art area]
- [P3] The live Home wallpaper is the lakeside cottage, while the Home mockups use the windmill. This is probably the "backdrop ignores configured wallpaper" item in requests-shared.md; confirm that the default Home wallpaper is the intended one. [left: configured-wallpaper item is outside home-discover]
- [P3] No bell dot (correct with no unread). The header avatar is a dark square (fixture).

## live/discover.png
- FIXED: the wallpaper is sharp. The compatibility hint now reads "Select an instance to see compatibility" (good).
- [P2] Empty/initial state: unchanged. A 575px-tall empty slab has only "No projects found / Try another search or adjust your filters." in the middle. The user has not searched, so the copy is misleading, and offline it should say it could not reach CurseForge and offer Retry. There is no icon and no action → split it into offline/error (with Retry), initial (popular results or "Search CurseForge for mods"), and no-matches (with "Clear filters") (pages/discover/results_panel.slint:38/61).
- [P3] The "Choose instance" placeholder still uses full-white ink like a real value; it should be muted, like "Search projects" (pages/discover/filter_panel.slint).
- [P3] Minecraft 1.21.1 and Loader Fabric are preselected with no instance chosen; these look like stale defaults, not "Any" (pages/discover/state.slint).
- [P3] The empty-state type (20/600 title, 16px line) is small for a panel this large; there is no illustration. [left: sizes kept to match the rest of the panel]

---
Summary (worst problems remaining):
1. The Home hero skin is still a flat, front-on 2D slab, about 45px too short, with a hard grey "pill" under the feet that reads as a scrollbar (P1/P2, in 01–07). Live, with no skin, an empty bordered card with a user icon replaces it.
2. The live Home card fallbacks are flat saturated gradient slabs, and the live Discover first-load state is a giant empty panel saying "No projects found", with no offline message, Retry or icon (P2).
3. Polish drift everywhere else: the warm brown popover tint against the cool panels, regular-weight menu and dropdown values (the mockup uses medium), chevrons 3–4px off, thin "+" glyphs, small header icons 3px low, and rail cards 2px right (P3). All see-through popups, the wallpaper pixelation and the header underline/bold/maximize items are fixed.

---
## Fix round status (home-discover, commit 5fc22e9)
- P1/P2 fixed: live Home card slabs (blurred wallpaper fallback), selected card flat art, live/discover first-load and error states (Couldn't reach <source> + Retry; true empty separate; Clear filters for no matches).
- P1/P2 left, owned by the skin agent: hero 3D figure and angle, hero contact shadow, live no-skin placeholder card.
- P2 caveat: the seeded screenshots are flat gradients, so seeded live cards still look flat (fixture). Requested in requests-shared.md.
- P3 left: shared icon, ItemIcon palette, Tokens.panel and the pages/panels rows (outside this area), plus the items marked above.
- Checks: clippy -D warnings and tests pass for vx-ui-discover, vx-ui-home and vx-ui-pages. Renders checked against 01, 04, 09, 10, 16 and live home and discover.
