# settings-2 requests (files I do not own)

For settings-1 (owns sidebar and pages/settings/**):
- Mockup 51 (Interface, Tab order and visibility): not checked against the mockup in my work. Its page is pages/settings/tab-order.slint, which settings-1 owns. Render with `Settings@51-settings-tab-order` and compare.
- pages/settings_more.slint: the sidebar block (SettingsNavRow and the sidebar Rectangle) was carried over verbatim. Its panel was replaced by `SettingsMoreContent` (pages/settings_more/content.slint). The sidebar still differs from mockups 43-53: nav icons are a "◈" glyph, and the mockup has Lucide icons and a heavier active bar.
- The Settings sidebar in the tour shows the active tab as an orange bar at the far left of the nav row. The mockup has the bar at x 107 over the row; the render has it inside the row at x 270. Sidebar layout is yours.
- vx-shell pages/settings.rs: tour fixture moved out to pages/settings_more.rs (`fill_tour`). `show()` calls it for the more sections.

For the lead (shared chrome, not in any page's files):
- Header: the logo is the spiral icon in the render, the mockup has the "V" mark. The header account chip reads "Sign in", the mockup reads "Pablo". The header icons are spaced differently (mockup gear at x 1322, render at 1321 on a 1920 canvas: fine, but the bell badge differs).
- Window background: the render uses a different wallpaper (windmill village); the mockup uses the cherry dusk scene. Both are wallpaper settings, outside my files.
- Shared rustfmt side effect: `cargo +1.100.0 fmt -p vx-shell` also reformatted crates/vx-shell/src/pages/accounts.rs, home.rs and skin.rs (formatting only). Those are not my commit.
- The slint build fails whenever any page has a deprecated property (viewport-height / viewport-y). It hit accounts.slint, horizon.slint and settings/controls.slint during this session. Those need content-height / content-y.

Bridge gaps (for whoever owns vx-content / vx-health / vx-shell):
- Storage usage has no screenshots category and no "other" folders row (shared, horizon, cache, logs, tmp). Usage shows "—" for Screenshots.
- No read-only update status method: the page calls check_for_updates when the Updates section opens (network check each open). A `get_update_status` would avoid that.
- About "About Slint" has no bridge action (no-op).

## Status (w2, shared-file pass)
- Sidebar: rows in pages/settings_more.slint now sit at x 106, width 330 (mockup 106-436), the active bar is at the row's left edge and the icon and label positions follow the core sidebar. Handled.
- Header: vortex logo kept (owner decision); "Pablo" chip and the gear tint on Settings handled.
- Window background: per-state wallpapers in the tour (lakeside for 25-54). Handled for the Settings states.
- Greeting "Hello, Pablo" in Appearance: handled in the tour (`pages/settings.rs`).
- Bridge gaps, the "Slint / About Slint" action and storage categories: left (bridge owners).
