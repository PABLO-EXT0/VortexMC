# Shared requests (append-only, from area fixers)

## From fix-b (instances, accounts, horizon)
- scripts/seed-fixture-home.sh: the live instance covers are the seeded screenshots, which are flat gradient PNGs (`png()` with a solid rgb). That is why five live cards read as bare colour blocks. Please make the seeded screenshots show a textured scene (or leave them out for some instances) so the live check shows real cover art. The card now falls back to the shared ItemIcon when there is no cover, but it cannot tell a flat fixture cover from real art.

## From settings-shared (fix2, batch d)
- crates/vx-ui-shell/src/lib.rs (tour, around line 598): state 38-settings-wallpapers loses the bell unread dot. `set_has_unread(true)` runs once per shot, so something on the 38 path (likely the wallpaper decode or `set_tour_theme`, which runs for 02/03 and the state after them) clears it again. Please set it after the wallpaper swap too, or re-set it when the decode finishes. Owner: vx-ui-shell.

## From area instance (findings-c)
- Relative time: crates/vx-ui-instance_more/src/lib.rs format_relative_age says "1 day ago" / "N hr ago"; vx-ui-settings_more/src/view.rs says "Yesterday" / "3 h ago". Pick one formatter (shared crate, e.g. vx-ui-core) and use it in both.
- Seeded live home (scripts/seed-fixture-home.sh) writes a flat teal cover for Northstar, so the live header shows a flat square. Regenerate with a letter-free image or no cover file so the header falls back to the ItemIcon tile.
- Optional: controls/item_icon.slint has a fixed corner radius (0.22 × size). Instance headers and world thumbnails use a clipped wrapper to get 6–8 px corners. A `radius` property would remove the wrapper.

## From area home-discover (findings-a)
- scripts/seed-fixture-home.sh: the `png()` helper writes each seeded screenshot as a single-hue gradient. `media_facts` (vx-content instance_media.rs) uses the newest screenshot as the instance cover, so every seeded Home card shows a flat colour slab. Write textured screenshots (e.g. copy a bundled wallpaper into minecraft/screenshots/), or leave screenshots out for cards that should fall back. Home now shows the blurred wallpaper for cards with no cover; verified with a seed without screenshots.
- controls/item_icon.slint: letter tints group by initial, so Cloth Config and Continuity (both "C") and eight Horizon tiles look identical. Hash the full item id (or name) into the six tints.
- icons/icons.slint: the search magnifier is a thin outline; the mockup glyph is heavier with a thicker handle (filter_panel.slint uses Icons.search). The "+" (Icons.plus) is thin at 18px; the mockup uses a 2px stroke about 14px.
- tokens.slint `Tokens.panel` (#16181CFA): the mockup Discover filter panel is warm glass with a gradient and a sunset glow at the right. Decide whether the filter panel should get its own gradient surface (DiscoverStyle.panel is Tokens.panel).
- app.slint: HomeHost does not bind a wallpaper, so HomeBackground draws nothing and the lakeside backdrop comes from the window. Not changed by home-discover.
