# Status: shared area (app.slint, tokens, controls, chrome, frame, host, icons, panels popovers, vx-ui-shell, vx-ui-frame)
Commit: 94bede9. Renders checked against mockups in /tmp/fix-final and /tmp/fix-r4.

## Cross-cutting (from all four findings files)
- Tour accent/wallpaper leak (A/C/D P1): [fixed] default accent captured before the tour, reset after 38; 39-54 amber. Verified 39, 50, 53 (only category colours remain teal, intentional).
- Popups/menus see-through: [fixed] instance picker, Dropdown and ContextMenu, Downloads/Notifications panels use opaque `Tokens.popover`. Found that the picker was already FF in source; the "ghost" was the old F2 build. Discover filter menus (A P1 x6) live in pages/discover/filter_menu.slint: [left: not my file, requested in requests-shared.md]. Sort popup (B 19): [left: pages/instances, requested].
- Header underline too short (A P2): [fixed] per-tab underline sized to its label. Active tab 600 (A P2): [fixed]. Wordmark 700 at 24px (A P2): [fixed], width matches mockup (95-214).
- Header glyphs (A P3, B P2, C P3, D P3): [fixed] gear now a cog with hole, refresh is the single-arrow glyph, download is a solid arrow over a bar. Bell stays the Lucide outline (mockup is an outline bell too). Header avatar radius 4px (B P2): [fixed].
- Maximize glyph in 07 (A P2): [fixed] tour sets maximized for 07, the restore glyph shows.
- Bell unread dot missing in tour (A P3, D P3): [fixed] every tour state sets has-unread; dot 10px at mockup offset.
- Discover wallpaper zoomed/pixelated (A P2 x3): [fixed in tour] mockups 09-54 now use the lakeside cottage like the mockups; the bundled 2560x1440 assets are not low-res.
- One panel surface token (B P2, C P2, D P2): [partly fixed] `Tokens.panel` and `Tokens.popover` defined; page owners must adopt (requests-shared.md).
- One toggle control (D P2): [partly fixed] `ToggleSwitch` now 48x26 / 20px knob / 3px inset, white off knob, near-black on knob. pages/settings and settings_more still use ToggleControl: [left: requested].
- Heading font rule (A P2, B P2, C P2, D P2): [partly fixed] `Type` global defined (Inter 700 headings, Space Grotesk for hero only). Page files still set Space Grotesk: [left: requested].
- ItemIcon fallback: [fixed] controls/item_icon.slint added. Used in downloads (live rows) and notifications rows. Discover results, rail cards, instance cards, mods/packs/shaders: [left: page owners adopt it; requested].

## Per-file items in my area
- A 05 download rows (P2): [fixed] ItemIcon (letter tile). Stopped-group warning tile kept (status icon).
- A 05/06 extra divider after last row (P3): [fixed].
- A 05 panel translucency (P2): [fixed] opaque popover fill.
- A 04 picker rows weight/position (P3): [left: pages/home/instance_picker row labels; not in this change].
- Hero skin, shadow, rail art, "Recently played" heading (A 01 P1/P2): [left: pages/home, not my area].
- B 17-24 glass/ font and icon items inside pages: [left: pages owners].
- D 37-53 (accent, font, toggle, dropdown alignment, chevrons, panel surface): accent [fixed]; the rest [left: pages/settings and pages/settings_more].
- C 50/54 accent teal: [fixed by the tour fix]. C 50 ignored-warnings icon, C 54 sparkle: [left: pages/instance].

## Final pass (requests from other areas)
- Backdrop ignores the configured wallpaper (settings request 1): [left: needs NativeHost to carry appearance.wallpaper; vx-ui-core and vx-shell are outside this area. Written up in requests-shared.md.] A builtin-id change was tried and reverted because the host never passes the value, so it would have been dead code.
- Filled icon set (settings request 2): [fixed] icons/*-filled.svg added and registered in Icons (commit 5898045).
- Tour seed wallpapers 17-24 (instances request): [fixed] mockups 09-54 use lakeside.
- Live shots: 50 and 54 amber in the tour: [fixed].
- ItemIcon adoption in instance pages, Discover results, rail cards: [left: page owners; ItemIcon is at controls/item_icon.slint].
