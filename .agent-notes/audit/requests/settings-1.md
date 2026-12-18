# Requests from settings-1

- icons (not owned by settings-1): the Linux mockups 37-42 use filled sidebar glyphs (palette, layout grid, house, speaker, shield-check, server, refresh, info). The icon set in crates/vx-ui-slint/ui/icons/ is outline. Add filled variants (or a filled set) for the settings nav, then SettingsNav in pages/settings/nav.slint can switch to them.

## Status (w2, shared-file pass)
- Sidebar glyphs: both sidebars (core `pages/settings/nav.slint` and `pages/settings_more.slint`) now use one icon per section from the same set. Storage uses `server`, Security uses `shield`. The "filled" look of the mockup palette, grid, house and speaker glyphs is NOT matched: no filled set exists in icons/, and drawing one is left.
- Mockup 51 (Tab order): not re-checked this pass.
