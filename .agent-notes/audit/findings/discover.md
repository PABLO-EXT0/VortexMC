# Discover (mockups 09-16) findings, status

Measured with pixel scans of the mockup and the render (1920x1080). Page origin on screen (87,146).

## Fixed
- F01 09-16: header and results panels 1392px wide, mockup 1428 (x 86..1514). Sort-by no longer runs to the panel edge. Fixed.
- F02 09-16: header panel top at 143, mockup 150. Fixed (panel y 4, height 262 kept).
- F03 09: "Install to" dropdown 291px, mockup 335px. Fixed.
- F04 09: "Show incompatible results" and "Compatible with ..." 16/15px, mockup 17px. Fixed.
- F05 09: column labels 17px, mockup 16px. Fixed.
- F06 09: "Search projects" 18px, mockup 17px. Fixed.
- F07 09: "Install to" label box and text now match (glyph x 1051 vs 1050). Fixed.
- F08 09-15: control value text inset 13px, mockup 19px. Fixed.
- F09 09: title 3px low. Fixed (glyph box 188..213 matches).
- F10 09-15: panel and menu background brown and translucent; mockup near-neutral dark. Fixed (#121517F2 panel, #131619FA menu). The wallpaper itself is a shell item (see requests).
- F11 10: Content menu cut at 300px, mockup shows all 7 items. Fixed (menu height = items*47+16, cap 390).
- F12 10-15: menu top 1px low. Fixed (anchor 186). Measured top 332, bottom 676, same as mockup.
- F13 10: check mark 5px left and 4px low. Fixed (check now 314..330 x, mockup 313..328).
- F14 10-15: menu item text 1px right. Fixed.
- F15 15: sort menu fits the panel. Fixed with the panel width change.
- F16 09/16: card name 20px, mockup 19px. Fixed.
- F17 09/16: name/author/category lines 1px high. Fixed.
- F18 09/16: category/updated line 15px, mockup 16px. Fixed.
- F19 09/16: install "+" icon sat 14px above the label. Fixed (icon centred in a full-height cell, 4px gap).
- F20 09/16: column dividers spanned 452..984, mockup 458..963. Fixed.
- F21 09: card data was placeholder ("Example author", "Performance" on every card). Fixed in fixtures (mockup names, authors, categories, times).
- F22 09: "Modern Menu" should read "Mod Menu". Fixed in fixtures.
- F23 16: Horizon cards all "Updated 2h ago". Fixed in fixtures.
- F24 error: "Try again" in the left column. Fixed (centred row). Same for "Create Horizon instance" in the no-horizon state.
- F25 error: column dividers showed in empty and error states. Fixed (visible only when results are ready).

## Left, with reason
- L01 09/16 card icons: generic cube (or sparkle for Horizon) instead of item artwork. The repo has no artwork for these items. Fallback shows, real icons load when the bridge supplies them.
- L02 09/16 install and search labels are 600 weight; the mockup reads closer to 500. This is a shared control weight (DiscoverButton), changing it needs a token decision. Filed as a request.
- L03 09 "Better Adventures" value text is about 3% narrower than the mockup. Font rendering difference, within 2px tolerance.

## Verified
- clippy -D warnings: vx-ui-discover, vx-ui-slint (passed).
- cargo test -p vx-ui-discover: 13 passed.
- Renders: .agent-notes/audit/after/09-discover.png, 10..15, 16-discover-horizon.png, discover-error.png. First renders: .agent-notes/audit/before/09-discover.png, 10..16.
