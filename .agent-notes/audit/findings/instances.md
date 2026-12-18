# Instances page findings (mockups 17, 18, 19)

Renders: before in .agent-notes/audit/before/, after in .agent-notes/audit/after/.

## Fixed
1. Cards: panel height 651 -> 653 (mock bottom edge 993/994). Card row pitch 310 -> 309, first row y 25 -> 26 (mock top 368). Card gap 18 -> 17.5 (mock columns at 116 / 553 / 991).
2. Card title 22px -> 21px and moved down 5px; loader moved down 2px; meta line 15px -> 17px and moved down 4px; separators widened to match the mock.
3. Card settings icon centred 1.5px further left, matching the mock.
4. Cards had no cover art in the screenshot fixture. Fixture now uses the bundled wallpapers as covers (Northstar, Sky Factory, Winterhold, Create Workshop, Better Adventures, Cherry Grove).
5. Toolbar title: Space Grotesk 36px -> Inter 34px bold (mock width 161px, previously 170px).
6. Filter tabs weight 600 -> 500 (mock tab widths).
7. Search placeholder and text moved 2px right; search icon enlarged to match mock weight.
8. Sort trigger text 16px -> 17px; chevron moved left 4px.
9. New instance: plus icon larger and moved to mock position; label moved to x 68.
10. View toggles: the active state now draws the mock's filled glyphs (3x3 block in cards view, three bars with thumbnail blocks in list view); the inactive state keeps the outline icons.
11. Compact rows: thumbnail and name moved 1px left, thumbnail border removed, loader 16px -> 17px with the mock's "/" spacing, play and settings icons moved up 4px and left 2-3px, hover and hit boxes recentred on the icons.
12. Sort state (19) now shows the compact list behind the popup, as in the mock. Previously it showed cards.

## Left, with reason
- Play icon is an outline triangle; the mock uses a filled triangle. The icon asset lives in ui/icons, which this page does not own. Request filed.
- Settings gear is a thin outline; the mock uses a bold filled gear. Same reason. Request filed.
- Grid/list inactive glyphs are the outline assets, which match the mock's inactive state.
- Cherry Grove cover uses the cherry-grove wallpaper; the mock shows a blossom-and-waterfall image. Not confirmed which bundled wallpaper matches, so left as is.
- Shell-level differences (header "Sign in" vs mock "Pablo" avatar chip, wallpaper choice, logo) are outside this page's files. Request filed.

## Verification
- `cargo +1.100.0 build --release --locked -p vx-shell --bin vortexmc`: pass.
- `cargo +1.100.0 clippy -p vx-ui-instances -p vx-shell --all-targets --locked -- -D warnings`: pass.
- `cargo +1.100.0 test -p vx-ui-instances`: pass.
