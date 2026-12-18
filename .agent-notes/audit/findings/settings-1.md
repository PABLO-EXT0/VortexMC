# settings-1 findings (mockups 37-42)

Method: renders via scripts/local-shots.sh; pixel bounding boxes compared against /home/user/mockups/Linux.
Before: /.agent-notes/audit/before/, after: /.agent-notes/audit/after/.

## Fixed
1. Panels sat 3 px high (rect y -3, mockup top 142/143, bottom 993). Now y 0. Fixed.
2. Page title 32px -> 30px (mock "Appearance" width 175 px, was 188). Title y +2. Fixed.
3. Sidebar heading "Settings" 3 px low. Fixed.
4. Nav pill 351 px wide ran to the panel edge; now 330 px (mock 106-436). Accent bar shortened to 24 px (mock). Nav label 19px -> 18px, weight 500. Fixed.
5. Row labels 19px -> 20px (mock "Theme" 62 px wide, was 59). Fixed.
6. Presets "Theme name" and Interface "Corner radius" labels were centred/offset (Text had no width). Now left at x 0. Fixed.
7. Tabs 7 px low (mock text top 266, was 273). Wallpapers tab x +2. Fixed.
8. Welcome card title 24px -> 28px (mock width 129 px). Fixed.
9. Wallpapers: "Rotation library" title 24px -> 22px and left aligned (was centred). Fixed.
10. Wallpapers grid 16 px low (first card top 611, mock 595). Now 595. Fixed.
11. Add image button 1 px high adjusted to mock 513-561. Fixed.
12. Deprecated viewport-* properties replaced with content-* in controls.slint and wallpapers.slint. Fixed.

## Left (with reason)
- Nav glyphs: mockup uses filled glyphs (palette, grid, house, speaker, shield). Icon set in icons/ is outline Lucide and is not mine. Filed in requests/settings-1.md. The Appearance nav item differs only by active colour, which matches the mockup.
- Wallpaper names/order in the tour (ours: Windmill dusk, Cherry Grove, Lakeside; mock: Lakeside, Cherry dusk, Aurora) come from the live vx-home catalog. Not a layout bug; the tour does not fake data. Left.
- Welcome text: tour shows "Welcome" (no account name). Mock shows "Hello, Pablo" from the signed-in account. Live data path, left.
- Header account chip ("Sign in" vs "Pablo") is shell chrome, not mine.
- Anti-aliasing and ±1 px differences remain in some labels.

## Verification
- `cargo +1.100.0 build --release -p vx-shell` passes after the other agents' in-progress edits settled (a transient horizon.slint error from another agent blocked the build for a while).
