# Review batch "a": Home tour 01–07, Discover tour 09–16, live/home, live/discover

Shared header findings (they apply to every render below and are listed once here):
- [P2] Header active-tab underline: it is only as wide as the old label measure (Home 277→311, about 34px), but the mockup underline spans the whole word (277→332, about 55px). On Discover it is 383→465 vs 383→467. Home is clearly too short → set the underline width to the label's full rendered width (crates/vx-ui-slint/ui/chrome/header.slint:117-120, underline-w = label.preferred-width looks wrong for "Home"; check for a stale measure or a font-weight mismatch between the measured and drawn text).
- [P2] Header active tab weight: the mockup active label ("Home"/"Discover") is bold, about 600–700. The render keeps the active label at 500, the same weight as the inactive labels, so it changes colour only → bold the active tab (chrome/header.slint:140).
- [P2] Header wordmark "VortexMC": the render uses 600 weight and looks lighter and narrower (95→201 vs mockup 95→214) → 700 weight, about 22px, to match the mockup (chrome/header.slint:88). The logo glyph itself is the owner's decision and is not flagged.
- [P3] Header utility icons (settings, refresh, download, bell): the render uses thin outline glyphs, but the mockup uses solid or filled, heavier glyphs. The settings gear in particular renders as a blobby "puzzle/flower" shape, not a toothed cog → use a proper cog and match the stroke weight (crates/vx-ui-slint/ui/icons/icons.slint).
- [P3] The bell unread dot is missing in tours 01/02/03/04/05/07/09–16 but present in 06. Every mockup shows the dot, so the tour seed's unread state is inconsistent → seed one unread notification for all tour states.

## 01-home-bookshelf.png
- [P1] Hero skin: it renders as a flat, front-on, low-res 2D blocky figure with no hat, no suit detail, no 3D tilt and no lighting. The mockup shows an angled 3/4 3D model with a hat, suit and lit shading. It looks like a placeholder, not a finished feature → render the 3D or isometric skin preview as in the mockup (pages/home/hero.slint).
- [P2] Skin shadow: a hard-edged dark rounded "pill" bar about 140×18px sits at y≈466–484, about 20px below the feet and detached from them. It reads as a stray UI bar. The mockup has a soft, feathered elliptical shadow directly under the feet → use a blurred ellipse touching the feet (pages/home/hero.slint).
- [P2] Recently-played card instance icons: all four use the same generic amber pentagon on a dark navy tile. The mockup gives each instance its own art (lantern on blue, chest on blue, crafting table on orange, diamond block on teal) on a coloured gradient tile. It looks monotonous and unfinished → show the instance icon art or a per-instance coloured tile (pages/home/instance_card.slint).
- [P2] The "Recently played" heading uses Space Grotesk 27/600, about 212px wide at x 86→298, y≈557. The mockup uses an Inter-like bold face, about 198px wide (87→285), y≈553 → match the mockup face and size and move it up about 4px (pages/home/recent_rail.slint:28).
- [P3] "Hello, Pablo": slightly smaller in the render (332→631 vs 330→640) and about 5px lower (baseline ~300 vs ~295) → bump the size about 3% and move it up about 5px (pages/home/hero.slint).
- [P3] Selected card art: the render shows a sunset cabin, the mockup forest cliffs with a railway. Probably seed data, but the tour seed should use the mockup art.
- [P3] Rail cards 3–5 sit about 1–2px right of the mockup (cards at 950/1252/1554 vs 949/1250/1552), so the inter-card gap is uneven (21–22 vs 21) → fix the gap rounding (pages/home/recent_rail.slint).
- [P3] Small-card subtitles ("Yesterday", "5 days ago"): about 1px larger and wider than the mockup, and slightly lower (y 960 vs 959) (pages/home/instance_card.slint).
- [P3] The "Northstar" name chevron is smaller and thinner than in the mockup and sits 1–2px right (pages/home/instance_card.slint).
- [P3] Wallpaper carousel pill: the chevrons are heavier, and the image glyph is an outline instead of the mockup's filled picture glyph.

## 02-home-cherry-dusk.png
- Same findings as 01 (the skin is flat and has no hat, the shadow bar is detached, the icons are generic pentagons, the "Recently played" font is wrong, and the selected-card art differs).
- [P2] Hero skin contrast: on the purple cherry wallpaper the dark, flat skin almost disappears into the tree trunk. With no rim light or shading it is nearly invisible (the mockup's 3D lit skin stays readable). This makes the 01 P1 worse.
- [P3] The shadow bar under the skin is barely visible here, so it looks different from 01, which also shows it is not a real shadow.

## 03-home-aurora.png
- Same findings as 01/02. The accent follows the wallpaper correctly (teal Launch button, SELECTED text, tab underline).
- [P3] The skin sits on the snowy trees and is a low-contrast, dark, flat rectangle (see 01 P1).

## 04-home-choose-instance.png
- [P1] Instance picker popup: the content behind it shows through. "Recently played" ("…cently played") is clearly readable behind the Cherry Grove/Better Adventures rows, and the SELECTED badge and the card art edge bleed through the lower rows. The mockup popup is opaque, so nothing behind it is readable. The source sets background #1A1814F2, yet the render shows about 25–30% bleed, so something is compositing it at lower alpha: an opacity animation captured mid-fade, or a software-renderer dirty-region artifact. Verify on a real frame and, if confirmed, make the popup opaque or blur what is behind it (pages/home/instance_picker.slint:20, pages/home.slint:54).
- [P3] Picker row labels: the render uses regular (400) weight, the mockup medium (500). Rows also sit about 1px lower (pages/home/instance_picker.slint).
- [P3] The selected check is thinner and smaller than in the mockup.

## 05-downloads.png
- [P2] Download rows: each row uses a generic outline "download tray" glyph on a grey tile. The mockup uses the item's own art (grass block, lantern, diamond block) → show the project icon and keep the glyph only as a fallback (pages/panels/downloads.slint).
- [P2] Panel translucency: the windmill blades show clearly through the panel at x≈1440–1480. The mockup panel is near-opaque and dark → raise the panel's alpha or blur what is behind it (pages/panels/frame.slint).
- [P3] There is an extra divider under the last row (Sodium) at y≈458, so the panel ends in a stray line. The mockup has no divider after the last item → draw dividers only between rows (pages/panels/downloads.slint).
- [P3] "Pause all" is about 1px smaller and lighter than in the mockup. Item titles are 600 weight where the mockup looks 700.

## 06-notifications.png
- [P2] Notification icons: generic outline refresh and download glyphs on grey tiles. The mockup uses colourful item art tiles (grass block, lantern, diamond) (pages/panels/notifications.slint).
- [P2] Panel translucency: the windmill and house show through, as in 05 (pages/panels/frame.slint).
- [P3] There is an extra divider after the last row ("Better Adventures added") at y≈458 (pages/panels/notifications.slint).
- [P3] Row titles are slightly wider and lighter than the mockup's ("Sodium finished downloading" ends at 1411 vs 1397).

## 07-home-maximized.png
- [P2] Caption maximize button: in the maximized state the mockup shows the "restore" glyph (two overlapping squares). The render still shows the single "maximize" square, so the button does not reflect the window state → switch the glyph when `maximized` is set (crates/vx-ui-slint/ui/frame/caption-linux.slint / caption-windows.slint; app.slint passes `maximized: root.window-maximized`, so either the tour does not set it or the caption ignores it).
- Everything else matches 01 (same P1/P2 skin and icon issues).

## 09-discover.png
- [P2] Page wallpaper: the background is the windmill wallpaper zoomed in about 2× and visibly upscaled. The wheat on the right (x>1520) is blocky and smeared, and the stone block at the bottom right is a blurry, pixelated blob. This is exactly the "background is pixeled" complaint. The mockup Discover uses a sharp lakeside-cabin image at native scale → render the page wallpaper at full resolution with the same cover crop as Home, with no extra zoom, and check how the wallpaper is decoded or resized (crates/vx-ui-slint/ui/app.slint:63-64, crates/vx-ui-shell/src/lib.rs wallpaper load).
- [P2] Result icons: all 15 rows use the same pale cube glyph on a slate or lavender tile. The mockup uses colourful per-mod art (diamond block, lantern, grass, chest…). The grid looks unfinished, like a wireframe → show project icons with a coloured fallback per category or hash (pages/discover/result_card.slint).
- [P2] The "Discover" title uses Space Grotesk 34/700 (widgets/page.slint:6). The mockup title looks like the Inter-family bold used across the panels (rounder "c", narrower "D") → confirm the font and match it.
- [P3] Meta line ("Performance · 2h ago"): the render squeezes the dot with single spaces and uses greyer, larger text. The mockup has about 12px of padding on each side of the dot ("Performance  ·  2h ago") in a lighter grey → add spacing around the separator (pages/discover/result_card.slint).
- [P3] Install button: the "+" is small and thin in the render. The mockup "+" is larger with a heavier stroke and about 8px of space before "Install", and the label is 1–2px lighter → enlarge the plus glyph (pages/discover/result_card.slint).
- [P3] Filter dropdown values ("Mods", "Fabric"…) are regular weight in the render and medium in the mockup. The chevrons sit about 3px further right (324 vs 321) and are lighter (pages/discover/filter_panel.slint).
- [P3] The incompatible-results toggle's off track is warm brown-grey in the render and cool neutral grey (#5A5D66-ish) in the mockup.
- [P3] Field fills (search, dropdowns) are slightly lighter and more translucent than in the mockup, and the search field border is brighter.
- [P3] "Nature's Compass" uses a straight apostrophe where the mockup has a typographic ’ (fixture data).

## 10-discover-content.png
- [P1] Content dropdown menu: the content behind it shows through. "Show incompatible", the toggle, and the "Sodium"/"Lithium" rows are readable through the menu, and the bright wallpaper strip between the two panels (y≈412–432) shows through as a peach band. The menu should be opaque (the mockup fully hides everything under it). The source says background #131619FA, so this is a compositing or partial-redraw problem. Verify, then fix (pages/discover/filter_menu.slint:16, pages/discover.slint:66).
- [P3] Open trigger: the render adds an amber border and flips the chevron up. The mockup keeps the closed style (no border, chevron down) while the menu is open. This is a reasonable enhancement, but it differs from the mockup.
- Plus all of the 09 findings.

## 11-discover-loader.png
- [P1] The same see-through menu: a ghost "Install" label is visible behind the "Quilt"/"Forge" rows (the Sodium row's Install button) (pages/discover/filter_menu.slint).
- [P3] Open-trigger styling differs (see 10). Plus the 09 findings.

## 12-discover-minecraft.png
- [P1] The same see-through menu: the "Iris Shaders" title and "IrisShaders" are legible through the "1.20.6"/"1.20.1" rows (pages/discover/filter_menu.slint).
- Plus the 09 findings.

## 13-discover-category.png
- [P1] The same see-through menu: the Install buttons of Iris, Jade and Waystones ghost through the "API and library"/"Magic"/"Automation" rows (pages/discover/filter_menu.slint).
- Plus the 09 findings.

## 14-discover-source.png
- [P1, less visible] The same menu translucency. It is less obvious here because only the panel background is behind the menu.
- Plus the 09 findings. The geometry and copy match the mockup ("…mpatible with Better Adventures" is clipped in the mockup too).

## 15-discover-sort-by.png
- [P1] The same see-through menu: AppleSkin's "Install" button ghosts behind "Recently updated", and the "…ible with Better Adventures" text is visible behind "Relevance" (pages/discover/filter_menu.slint).
- Plus the 09 findings.

## 16-discover-horizon.png
- [P2] All 15 Horizon results use the same sparkle glyph on a green tile, so the grid looks auto-generated. The mockup gives each mod its own art → use per-project icons or vary the fallback by category (pages/discover/result_card.slint).
- [P2] Same zoomed, pixelated wallpaper as 09.
- Plus the 09 typography, meta-spacing and "+" findings.

## live/home.png
- [P1] No skin at all: the hero's left area (x 100–300, y 170–480) is empty, but "Hello, Pablo" still starts at x=332, leaving a large unexplained hole. There is no default Steve/Alex fallback and no loading placeholder → always render a skin (the default skin when none is cached) or left-align the greeting when the skin is absent (pages/home/hero.slint).
- [P1] The status reads "Offline" but the dot is still green (#99DFB1, sampled at 338,359). Green means online → use a grey or red dot for Offline, bound to the status (pages/home/hero.slint:23 hard-codes #99DFB1FF; crates/vx-ui-home/src/lib.rs only changes the text).
- [P2] Card art fallback: instances without a thumbnail render as flat single-colour gradient slabs (green, magenta, teal, olive, slate) with nothing on them except a generic pentagon. It looks like an AI-generated placeholder and is very bland next to the photographic wallpaper → use a patterned or blurred version of the wallpaper or loader art, and the instance icon (pages/home/instance_card.slint).
- [P2] The selected "Northstar" card is a flat teal slab, so the "SELECTED" badge, the title and the meta float on a plain colour, with no visual reason for the card to be larger.
- [P3] The live data reproduces the mockup text exactly ("Northstar / Horizon / 1.21.4 / 12 min ago", "Yesterday", "3 days ago"…). Check that the seeded home is not reading tour fixtures.
- [P3] Same header findings (short underline, light wordmark, gear glyph); there is no bell dot.

## live/discover.png
- [P2] Empty or initial state: before any search, the large results panel (about 575px tall) is blank except for a small "No projects found / Try another search or adjust your filters." in the middle. On first load the user has searched nothing, so "No projects found" is misleading. If this is offline or a network failure, it should say so and offer Retry. There is no icon, illustration or action button → add distinct states: offline/error with Retry, "Popular on CurseForge" default results, and a real no-matches state with a "Clear filters" button (pages/discover/results_panel.slint:38/61).
- [P2] The wallpaper is zoomed in and pixelated (wheat and stone at the bottom right) (see 09).
- [P3] The "Choose instance" placeholder uses the same full-white ink as real values. It should use the muted placeholder colour, like "Search projects" (pages/discover/filter_panel.slint).
- [P3] Minecraft defaults to 1.21.1 and Loader to Fabric with no instance chosen. These look like stale fixture values, not "Any".
- [P3] The empty-state text block sits a little below the panel's vertical centre (it is centred around y≈720 in a panel spanning 432–1005, whose centre is about 718). That is fine, but the size and weight are small for the panel.

---
Summary (worst problems):
1. Popups and dropdown menus on Home (instance picker) and Discover (all six filter menus) are see-through: the text and buttons behind them are clearly legible (P1, 7 renders). Downloads and Notifications panels are also too translucent.
2. The Home hero skin is a flat, low-res 2D placeholder with a detached pill "shadow". Live it disappears entirely and leaves a hole, and "Offline" shows a green dot.
3. There is no real art anywhere: every Discover result, download, notification and rail card uses one generic glyph (cube, pentagon, sparkle, tray). The Discover wallpaper is zoomed about 2× and visibly pixelated. The header underline, bold active tab and maximize-restore state are also wrong.
