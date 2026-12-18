> MANAGER NOTE: how to use this file
> - This list was made by eye at medium confidence. Use it as a guide, not as law.
> - Pages of the same kind share one outer frame: header, the content's top edge (143) and the left edge.
> - The right edge is shared within a family, e.g. all Settings sections, or all instance-detail tabs. Do NOT shrink Home, or the two-panel pages (Skin, Accounts), to a single 1478 edge. Their side panels are part of the design. Only line up their outer edges with the header's right group.
> - Settings rows use one pitch of 80. Every Settings control right-aligns to one edge.
> - On Windows, never show Linux text.
# Mockup audit (1920x1080, 54 screens, Linux and Windows twins)

Method: visual pixel estimates from the PNGs (about ±4 px). Linux checked first by family, then each Windows twin against its Linux twin. Open popovers and dropdowns (04, 05, 06, 10-15, 19, 30, 45), 07 Maximized and 08 Close-hover are expected states, not errors. Per-screen entries apply to both OS twins unless marked Windows.

Result: every Windows screen matches its Linux twin except the window buttons (and 08). The one OS-specific mistake is 49 Windows (see below).

## (a) Canonical values

Items marked "proposed" are not in START-HERE.md; they are the value most screens already use, set here so builders have one number.

| Element | Canonical | Source |
|---|---|---|
| Top header height | 86 px; separator at y 86 | START-HERE |
| Top nav text left edges | Home 277, Discover 383, Instances 517, Skin 665, Accounts 754, Horizon 893 | START-HERE |
| Windows caption glyph centers | x 1752 / 1819 / 1886, y 43 | START-HERE |
| Linux caption circle centers | x 1759 / 1817 / 1874, y 43 | START-HERE |
| Header right separator | x 1711 | START-HERE |
| UI font / Home heading | Inter / Space Grotesk Bold | START-HERE |
| Content panel left edge | x 86 (all families) | measured, 01-54 |
| Content panel top edge | y 143 (proposed; Settings and most full-page panels; 139 and 142 are within tolerance) | proposed |
| Content panel right edge | x 1478 (proposed; instance pages 26-36, 50, 54) | proposed, open decision |
| Settings two-column grid | sidebar 86-458, content 478-1451, both y 143-993 | measured, 37-53 (1451 vs 1478 is an open decision) |
| Settings sidebar title / section labels | "Settings" x 121, y 200; labels y 322, 548, 728, 862 | measured |
| Settings sidebar item pitch | 45-46 px | measured |
| Settings page title | x 520, y 200 | measured |
| Settings form row pitch | 80 px (label x 520) | measured, 37 |
| Settings control right edge | x 1410 | measured, 37-48 |
| Instance header panel | x 86-1478, top 139, bottom 311 | measured, 26-36, 50, 54 |
| Instance header Launch button | x 1262-1437, y 173-222 | measured |
| Instance tabs (text left) | Overview 125, Content 250, Saves 364, Diagnostics 457, Settings 604-607; active underline y 297-299 | measured |
| Instance control right edge | x 1432 | measured, 36 |
| Instance footer buttons | Cancel 1080-1224, Save changes 1240-1432, y 905-952 | measured, 36 |
| Instance settings row pitch | 84 px | measured, 36 |
| Discover grid columns | x 112-533, 557-991, 1015-1450; row pitch 108 | measured, 09-16 |
| Instances card columns | x 115-535, 553-973, 991-1411; row pitch 310 | measured, 17-19 |
| Accounts row pitch | 110 px | measured, 23-24 |
| Northstar content row pitch | 112 px | measured, 27-30 |
| Northstar Saves world row pitch | 144 px | measured, 31-35 |
| Popover | width 494, top 96 | measured, 05-06 |
| Corner radius | 12 px (from 40 Interface setting); not pixel-measured | stated in mockup, unverified |
| Font sizes | not measured; use START-HERE fonts above | unmeasured |

## (b) Per-screen issues

Home family (01-08): panel right edge drift applies to all eight.
- 01-Home-Bookshelf: recent-row panel right edge — mockup shows 1831, should be 1478 (canonical).
- 02-Home-Cherry-dusk: recent-row panel right edge — mockup shows 1831, should be 1478 (canonical).
- 03-Home-Aurora: recent-row panel right edge — mockup shows 1831, should be 1478 (canonical).
- 04-Home-Choose-instance: recent-row panel right edge — mockup shows 1831, should be 1478 (canonical).
- 05-Home-Downloads: recent-row panel right edge — mockup shows 1831, should be 1478 (canonical). Popover (990-1484, top 96) is an expected state.
- 06-Home-Notifications: recent-row panel right edge — mockup shows 1831, should be 1478 (canonical). Popover (1050-1544, top 96) is an expected state.
- 07-Home-Maximized: recent-row panel right edge — mockup shows 1831, should be 1478 (canonical). Maximized state is expected.
- 08-Home-Close-hover: recent-row panel right edge — mockup shows 1831, should be 1478 (canonical). Close-hover state is expected.

Discover family (09-16):
- 09-Discover: search panel right edge — mockup shows 1514, should be 1478 (canonical).
- 09-Discover: search panel top edge — mockup shows 149, should be 143 (canonical). Off by 6.
- 09-Discover: Install-to dropdown right edge — mockup shows 1476, should be 1410 (Settings control edge) or 1432 (instance control edge); pick one.
- 09-Discover: default Install-to value "Better Adventures" — Home selection is Northstar; inconsistent state (low).
- 10-Discover-Content: panel right edge — mockup shows 1514, should be 1478 (canonical); top 149 should be 143.
- 11-Discover-Loader: panel right edge — mockup shows 1514, should be 1478 (canonical); top 149 should be 143.
- 12-Discover-Minecraft: panel right edge — mockup shows 1514, should be 1478 (canonical); top 149 should be 143.
- 13-Discover-Category: panel right edge — mockup shows 1514, should be 1478 (canonical); top 149 should be 143. Popover overlaps "Show incompatible results" text (expected popover; keep text clear).
- 14-Discover-Source: panel right edge — mockup shows 1514, should be 1478 (canonical); top 149 should be 143. Popover overlaps "Compatible with" text (expected popover).
- 15-Discover-Sort-by: panel right edge — mockup shows 1514, should be 1478 (canonical); top 149 should be 143. Popover overlaps "Compatible with" text (expected popover).
- 16-Discover-Horizon: panel right edge — mockup shows 1514, should be 1478 (canonical); top 149 should be 143.

Instances family (17-19):
- 17-Instances-Cards: header panel right edge — mockup shows 1441, should be 1478 (canonical).
- 17-Instances-Cards: header panel top edge — mockup shows 151, should be 143 (canonical).
- 18-Instances-Compact: header panel right edge — mockup shows 1441, should be 1478 (canonical).
- 18-Instances-Compact: header panel top edge — mockup shows 151, should be 143 (canonical).
- 19-Instances-Sort: header panel right edge — mockup shows 1441, should be 1478 (canonical).
- 19-Instances-Sort: header panel top edge — mockup shows 151, should be 143 (canonical).

Skin family (20-22):
- 20-Skin-Catalog: profile panel width — mockup shows 86-950 (864 wide), should be 86-1478 (canonical).
- 20-Skin-Catalog: catalog panel right edge — mockup shows 1420, should be 1478 (canonical).
- 21-Skin-My-Skins: profile panel width — mockup shows 86-950, should be 86-1478 (canonical).
- 21-Skin-My-Skins: catalog panel right edge — mockup shows 1420, should be 1478 (canonical).
- 21-Skin-My-Skins: LabyMod and Critical source tabs hidden; 20 and 22 show them. Keep all tabs on every Skin page unless hiding is intended (low).
- 22-Skin-Capes: profile panel width — mockup shows 86-950, should be 86-1478 (canonical).
- 22-Skin-Capes: catalog panel right edge — mockup shows 1420, should be 1478 (canonical).

Accounts family (23-24):
- 23-Accounts-3-players: header panel right edge — mockup shows 1231, should be 1478 (canonical).
- 23-Accounts-3-players: header panel top edge — mockup shows 161, should be 143 (canonical).
- 23-Accounts-3-players: Add-a-profile panel — mockup shows 1253-1755 (outside the 1478 grid), should sit inside 86-1478 (canonical).
- 24-Accounts-20-players: header panel right edge — mockup shows 1231, should be 1478 (canonical).
- 24-Accounts-20-players: header panel top edge — mockup shows 161, should be 143 (canonical).
- 24-Accounts-20-players: Add-a-profile panel — mockup shows 1253-1755, should sit inside 86-1478 (canonical). The other-player list scrolls inside its panel only (correct).

Horizon (25):
- 25-Horizon: header panel right edge — mockup shows 1466, should be 1478 (canonical).
- 25-Horizon: header panel top edge — mockup shows 161, should be 143 (canonical).

Northstar instance pages (26-36):
- 28-Northstar-Resource-packs: list icons reuse the mod placeholders (cube, lantern, crate) — should show resource-pack icons (content mismatch).
- 29-Northstar-Shaders: list icons reuse the mod placeholders — should show shader icons.
- 31-Northstar-Worlds: world thumbnails reused across Worlds, Screenshots, Servers, Backups — should be unique per tab.
- 32-Northstar-Screenshots: thumbnails reused from Worlds — should be screenshot images.
- 33-Northstar-Servers: thumbnails reused from Worlds — should be server icons.
- 34-Northstar-Backups: thumbnails reused from Worlds — should be backup entries.
- 36-Northstar-Settings: row pitch — mockup shows 84 px, should be 80 px (canonical Settings pitch) unless instance settings is a deliberate exception.

Global Settings (37-49):
- 38-Settings-Wallpapers: teal accent and aurora wallpaper with "Match accent to wallpaper" on — 37 and 39 show orange #FFBC79 with Lakeside; should match the other settings states (medium).
- 43-Settings-Launcher: "Show on Discord" dropdown left edge — mockup shows 1131, narrower than other dropdowns; should match the standard dropdown width (low).
- 49-Settings-About: row pitch — mockup shows 95 px, should be 80 px (canonical).
- 49-Settings-About (Windows only): Platform value — mockup shows "Linux / x86_64", should be "Windows / x86_64" (OS-wrong text).

Settings tab pages (50-54):
- 51-Settings-Tab-order: row pitch — mockup shows 86 px, should be 80 px (canonical).
- 52-Settings-Audit-log: dropdown right edge — mockup shows 1404, should be 1410 (canonical).
- 52-Settings-Audit-log: row pitch — mockup shows 78 px, should be 80 px (canonical).
- 53-Settings-Usage: legend row pitch — mockup shows 71 px, should be 80 px (canonical), unless the legend is a deliberate compact list.
- 53-Settings-Usage: file name says "Usage" while the page title reads "Storage" (low; naming only).
- 54-Northstar-Mod-information: Remove mod right edge — mockup shows 1424, should be 1432 (instance control edge).

Count: 64 per-screen entries (both OS twins apply, except the one Windows-only entry under 49).

Other notes:
- 46 Storage (72.4 GB total) and 53 Storage usage match arithmetically (41+13+7+6+4+1.4 = 72.4).
- 50 Ignored warnings: control edge 1436 and header top 139 are within tolerance; no issue.
- 26 Overview and 35 Diagnostics: no issue beyond the family.
- 30 Build profile, 45 Interrupted downloads: expected open dropdowns.

## Top issues (ranked by pages affected)

1. Content right edge drifts across families: 1831 (Home), 1514 (Discover), 1441 (Instances), 950/1420 (Skin), 1231/1755 (Accounts), 1466 (Horizon), 1478 (Northstar), 1451 (Settings). Canonical 1478 (proposed). Affects about 45 pages.
2. Panel top edge drifts: 151 (Instances), 161 (Accounts, Horizon), 149 (Discover) vs canonical 143. Affects 17-19, 23-25, 09-16.
3. Settings form row pitch varies: 71, 78, 80, 84, 86, 95. Canonical 80. Affects 36, 49, 51-53.
4. Skin 20-22: two panels at 950 and 1420 instead of one 1478 width.
5. Accounts 23-24: Add-a-profile panel at 1253-1755 sits outside the grid.

Open decision: whether Settings (478-1451) should move to the 1478 canonical right edge.
