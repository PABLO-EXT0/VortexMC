# Instance area fix status (batch c) — commit 83f9bab

Renders: /tmp/fix-instance/*.png (tour 26–36, 50) and /tmp/fix-instance/live/*.png (seeded home).

## Fixed
- [P1] Shaders / Diagnostics tabs clipped (29, 35, live diagnostics): tabs sized from label width (pages/instance.slint, instance/content.slint). Saves sub-tabs too (instance_more/saves.slint).
- [P1] Base build blank (live overview): shows "Not set" (overview.slint, content dropdown). The seeded home has no base_title from the backend; see requests-shared.md.
- [P1] Lowercase "horizon"/"performance" (breadcrumb, Details, build profile): display_label() in vx-ui-instance model.rs; Instance type too (pages/instance.rs).
- [P1] Window size "0 × 0" (live settings): empty fields + "Default" placeholder (pages/instance/more.rs, settings.slint).
- [P1] Teal accent on 50/54: fixed by the shared tour agent (accent reset after mockup 38). Verified 50 is amber in my render; 54 not re-checked.
- [P2] "1 days ago" pluralisation: vx-ui-instance model.rs and vx-ui-instance_more lib.rs ("1 day ago").
- [P2] Breadcrumb/meta separators: "  /  " in subtitle, save meta, server pings, instance item detail.
- [P2] Tab positions: header tabs within 1 px of mockup 26–27 and 31; Content tabs within 2 px.
- [P2] Title font (Inter), title y −3 px, thumbnail x −1 px.
- [P2] Panel fill: instance panels use the shared Tokens.panel (#16181CFA). Pixel check against mockup 27 showed the old #14161CE8 fill let too much wallpaper through.
- [P2] Overview: stat labels/values y, Details label size/weight, value right edge at 1437 (mockup), health "All good" gets a line ("No issues found in the last check.").
- [P2] Mod row name 20px/600, version 16px; field labels 16px/600.
- [P2] Dropdown chevron ⌄ (outline) and open-field accent border (build profile open = mockup 30).
- [P2] Toggle knobs: off-state knob is white (item_toggle, mod_information). Dark knob stays on.
- [P2] Saves sub-tabs at 19.5px, within 1 px of mockup 31; Back up / Open folder / Launch safe mode get a 1 px outline.
- [P2] Settings: dividers end at the field edge, window size gaps 4 px ("1280 × 720"), memory "6144 MB", Delete instance semibold, chevrons larger.
- [P2] Empty states: Content (icon + line + add action, sized to content); Diagnostics warnings/ignored/history (icon + title + line).
- [P3] Trailing divider under last mod row removed.

## Left (reason)
- Placeholder art / glyphs on items (mod rows, packs, shaders, warning row, ignored warning, mod information icon, world/instance covers): left for the shared ItemIcon work. The same mod shows ◆ on Content and ✦ on Mod information; left as is.
- World thumbnails (live saves): the backend's list_worlds gives no icon path, so the glyph stays. Needs data, not a view change.
- Warning row title y 2–3 px (35): not re-measured, left.
- Disabled buttons (Export pack, Check for updates, Prepare game) still low-contrast with no reason shown: needs a tooltip or helper line; left (P3).
- Header right cluster icons: the shared header agent changed them.
- Card top-edge border (P3), warning triangle offset (P3), "Ignored 0" count shift (P3): left.
- Content tab labels still about 2 px off mockup 27 (Resource packs, Shaders): within tolerance of the text font; left.

## Requests
See requests-shared.md (instance section).
