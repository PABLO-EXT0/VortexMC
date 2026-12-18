# Shared requests (append-only, from area fixers)

## From fix-b (instances, accounts, horizon)
- [DONE 9f6a1c0] seed screenshots are the bundled wallpapers, resized to 640x360. scripts/seed-fixture-home.sh: the live instance covers are the seeded screenshots, which are flat gradient PNGs (`png()` with a solid rgb). That is why five live cards read as bare colour blocks. Please make the seeded screenshots show a textured scene (or leave them out for some instances) so the live check shows real cover art. The card now falls back to the shared ItemIcon when there is no cover, but it cannot tell a flat fixture cover from real art.

## From settings-shared (fix2, batch d)
- [DONE 83e8529] save_tour_shot sets the bell dot again right before each snapshot. crates/vx-ui-shell/src/lib.rs (tour, around line 598): state 38-settings-wallpapers loses the bell unread dot. `set_has_unread(true)` runs once per shot, so something on the 38 path (likely the wallpaper decode or `set_tour_theme`, which runs for 02/03 and the state after them) clears it again. Please set it after the wallpaper swap too, or re-set it when the decode finishes. Owner: vx-ui-shell.

## From area instance (findings-c)
- [DONE 70ed890] one formatter, vx_ui_core::age::relative_age (long form, used by panels, instances, instance, instance_more, settings_more); discover cards keep relative_age_compact ("2h ago", the mockup's meta form). Relative time: crates/vx-ui-instance_more/src/lib.rs format_relative_age says "1 day ago" / "N hr ago"; vx-ui-settings_more/src/view.rs says "Yesterday" / "3 h ago". Pick one formatter (shared crate, e.g. vx-ui-core) and use it in both.
- [DONE 9f6a1c0] Northstar's cover is now a real wallpaper. Seeded live home (scripts/seed-fixture-home.sh) writes a flat teal cover for Northstar, so the live header shows a flat square. Regenerate with a letter-free image or no cover file so the header falls back to the ItemIcon tile.
- [LEFT] not done: needs a radius property and changes at each caller; optional. Optional: controls/item_icon.slint has a fixed corner radius (0.22 × size). Instance headers and world thumbnails use a clipped wrapper to get 6–8 px corners. A `radius` property would remove the wrapper.

## From area home-discover (findings-a)
- [DONE 9f6a1c0] textured screenshots from the bundled wallpapers. scripts/seed-fixture-home.sh: the `png()` helper writes each seeded screenshot as a single-hue gradient. `media_facts` (vx-content instance_media.rs) uses the newest screenshot as the instance cover, so every seeded Home card shows a flat colour slab. Write textured screenshots (e.g. copy a bundled wallpaper into minecraft/screenshots/), or leave screenshots out for cards that should fall back. Home now shows the blurred wallpaper for cards with no cover; verified with a seed without screenshots.
- [LEFT] not done: Slint 1.19 has no per-character string access, so a full-id hash needs an index computed in Rust and passed in; touches every ItemIcon caller. controls/item_icon.slint: letter tints group by initial, so Cloth Config and Continuity (both "C") and eight Horizon tiles look identical. Hash the full item id (or name) into the six tints.
- [LEFT] not done: the mockup glyph needs a side-by-side check; search.svg is shared with the toolbar. icons/icons.slint: the search magnifier is a thin outline; the mockup glyph is heavier with a thicker handle (filter_panel.slint uses Icons.search). The "+" (Icons.plus) is thin at 18px; the mockup uses a 2px stroke about 14px.
- [LEFT] not done: Tokens.panel is shared; a warm glass gradient needs its own surface decision. tokens.slint `Tokens.panel` (#16181CFA): the mockup Discover filter panel is warm glass with a gradient and a sunset glow at the right. Decide whether the filter panel should get its own gradient surface (DiscoverStyle.panel is Tokens.panel).
- [LEFT] not done: outside this pass (app.slint wiring). app.slint: HomeHost does not bind a wallpaper, so HomeBackground draws nothing and the lakeside backdrop comes from the window. Not changed by home-discover.

## Status (round 2 final pass)
Each item above is tagged [DONE <commit>] or [LEFT] with the reason. Left items: optional ItemIcon radius, ItemIcon letter-tint hashing, search and plus icon stroke weight, Tokens.panel warm glass gradient, HomeHost wallpaper binding.
