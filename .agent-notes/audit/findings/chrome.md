# Chrome audit: header, nav, caption, account chip, popovers (Downloads 05, Notifications 06, Maximized 07, Close hover 08)

Reference: /home/user/mockups/Linux/01,05,06,07,08 and Windows folder (caption differs).
Before renders: .agent-notes/audit/before/. Measurements are on the 1920x1080 canvas.

## Header (every mockup)
| # | Finding | Status |
|---|---|---|
| H1 | Settings/refresh/download glyphs sat at x 1342/1396/1450; mockup centres are 1322/1382/1442 (60 px pitch) | fixed: centres 1322/1382/1442/1502 |
| H2 | Tab labels 0.5 px too big (Discover 81 px wide vs 79 px) | fixed: 19.5 px |
| H3 | Account chevron 7 px wide and faint at x 1681; mockup 11 px at x 1672-1682 (centre 1677) | fixed: 18x10 box centred on 1677 |
| H4 | App icon 2 px high versus mockup (visible 21-61 vs 25-63) | fixed: y 23 (icon itself kept, owner asked to keep the vortex icon) |
| H5 | Linux caption glyph #F4F5F7 vs mockup #FAFAFA | fixed |
| H6 | Linux close hover #E5534B vs mockup #D34446 | fixed |
| H7 | Windows close hover #E81123 vs mockup #C42B1C; glyph #F4F5F7 vs #FAFAFA | fixed |
| H8 | Account avatar is a plain person glyph; mockup shows a pixel skin face (asset, from the skin renderer) | left: needs avatar asset from the bridge |
| H9 | Header glass tint is slightly bluer (38,42,52) than mockup (37,37,42) | left: Tokens.glass is shared by other glass surfaces; needs a design decision |
| H10 | Right group glyph sizes: mockup settings 21 px wide, download 15 px; render 18 px all | left: icon set is shared; differences under 3 px |
| H11 | Windows caption cannot be rendered locally (shell forces linux = target_os). Geometry checked by reading: buttons at 1719/1786/1853, glyphs at 1752/1819/1886 match the mockup | left: verify on Windows CI |

## Downloads (05)
| # | Finding | Status |
|---|---|---|
| D1 | "Pause all" was a 112 px chrome button with 14 px text; mockup is a text link, 16 px, right edge on 1452 | fixed: PanelLink |
| D2 | Downloads title 1 px low (128 vs 129) | left: within 1 px |
| D3 | Progress bar 1 px low (253 vs 252) | fixed |
| D4 | Row icons are generic download glyphs in a tile; mockup shows each instance's icon art (grass, lantern, cube) | left: needs per-instance icon in PanelLiveDownload (see requests) |

## Notifications (06)
| # | Finding | Status |
|---|---|---|
| N1 | "Mark all read" was a 124 px button with 14 px text centred, ending at 1493; mockup text is 16 px ending at 1512 | fixed: PanelLink |
| N2 | Row icons are generic glyphs; mockup uses instance icon art | left: same as D4 (requests) |

## Maximized (07)
| # | Finding | Status |
|---|---|---|
| M1 | Restore glyph (two overlapping squares) at 1816, circle 36 px; mockup matches | ok |

## Close hover (08)
| # | Finding | Status |
|---|---|---|
| C1 | Linux close hover colour (see H6) | fixed |
| C2 | Windows close hover full-height red (see H7) | fixed |
| C3 | Hover cannot be set from the tour; checked by code only | left: tour has no hover control |
