# Findings, round 2: batch d (settings tour 37–49, 51–53 + live/settings.png)

Checked against /home/user/mockups/Linux/<NN>-*.png at 1920x1080, with 2–3x crops side by side. Owner decisions are not flagged: vortex logo, amber default, teal on 38, OS caption buttons, data text, and the About demo row that was removed.

## Status of round-1 findings (verified in the new renders)
- Teal accent leaking into 39–53 (P1 x10): **FIXED**. Every page from 39 on is amber.
- Space Grotesk headings: **FIXED** (all Inter Bold now). The sizes are now off; see NEW below.
- Dropdown value centred: **FIXED**. Values are left-aligned at about x+20.
- Dropdown chevron (settings_more): **NOT FIXED**. The chevron is still a thin glyph of about 9px at the vertical centre, on every dropdown in both modules.
- Panel surface differs between the two modules: **FIXED**. Both modules now show the same near-opaque surface.
- Two toggle components: **FIXED**. Toggles on 41/42/43/48/51 match the mockup (48x26, near-black on-knob).
- Controls 3px narrow and too far left: **FIXED** (1198/1199–1410/1411).
- Sidebar group labels smaller or lighter: **PARTLY**. The size is right, but labels are still medium rather than semibold and sit 1–4px low (see NEW).
- Sidebar 3px left and rows drifting: **PARTLY**. Text x is now 172 (mockup 171). The row y drift has reversed direction (see NEW).
- Filled nav and search icons (P3): **NOT FIXED**. The filled SVGs now exist in icons/ (palette, dashboard, home, speaker, search, shield-check, download…), but pages/settings/nav.slint still uses the outline Lucide set.
- Active nav tint: **FIXED**.
- Label weight 500: **FIXED**.
- Bell unread dot: **FIXED** on 37, 39–53. It is still missing on 38 (see below).
- 37 "Hello, Pablo" size: **FIXED**. 37 Launch play glyph: **WORSE** (see below).
- 38 caption gap and outline: **FIXED**. 38 check badge: **PARTLY** (see below).
- 44 runtime rows y: **FIXED**. 44 slash spacing: **OVER-CORRECTED** (see below).
- 45 hint size: **NOT FIXED**. The text still ends at x≈961; the mockup's ends at 1030. 45 menu check: **NOT FIXED**. It is still a thin tick of about 12px.
- 46 baseline and bold: **FIXED**.
- 47 status shield: **NOT FIXED**. It is still an outline shield with a check, although shield-check-filled.svg now exists.
- 48 status icon filled: **PARTLY**. The circle is filled now, but it is too small and its check is a hairline.
- 49 wordmark font and slash spacing: **FIXED**.
- 51 Home toggle disabled look and chevron dimming: **FIXED**. Drag handle: **FIXED**.
- 52 last divider, timestamps x, search placeholder gap: **FIXED**.
- 53 bar fill and segment gaps: **FIXED**. 53 legend markers: **WRONG FIX**. The round-1 note said "12px circles", but the mockup actually uses rounded squares of about 14px (see below).
- live: wallpaper preview mismatch: **FIXED** (the backdrop is now Lakeside). Panel alpha: **FIXED**. "Welcome" instead of "Hello, Pablo": **FIXED**.

## Shared across every settings page (listed once)
- [P2][fixed] settings_more page titles are about 2px too large. "Launcher" ends at x=667 against 658, "Downloads" at 694 against 683, and "Security & privacy" at 805 against 787 (about 6% wide). Titles in pages/settings ("Interface", "Appearance") match. The cause is content.slint:22 font-size 32px, where pages/settings uses 30px → use 30px, the same as settings/controls.slint:9 (crates/vx-ui-slint/ui/pages/settings_more/content.slint:22)
- [P2][fixed] Row labels render at 20px/500 and are about 4% wider than the mockup's, for example "Restore appearance" spans 521–712 against 520–703, and "Discord Rich Presence" ends at 735 against 725. The mockup's labels are about 19px. Across a full column this makes every label look slightly heavy and crowded → font-size 19px (settings/controls.slint:142, settings_more/common.slint:26)
- [P2][fixed] Dropdown chevrons are a thin, small (about 9px visible) glyph on the vertical centre line. The mockup's chevron is a heavier, about 12–14px glyph about 3px above centre (at x≈1384, y≈text-centre−4). This is visible on every dropdown (37, 38, 39, 40, 41, 43, 45, 52) → use a heavier chevron icon (2.5px stroke) or the filled chevron, and set y to 12px (settings/controls.slint:41, settings_more/common.slint)
- [P3][fixed] Value-button and dropdown labels are 16px and about 7% narrower than the mockup's ("Save preset" is 89px wide against 96, "View breakdown" 1241–1367 against 1238–1371) → 17px/500 (settings/controls.slint:40, settings_more/common.slint)
- [P3][fixed] The sidebar and search field still use outline Lucide glyphs. The mockup uses the filled Material set, which now exists as icons/*-filled.svg. In the mockup the glyphs also sit about 3–4px above the text centre, not on it → switch nav.slint:14–17 to Icons.palette-filled, dashboard-filled, home-filled, speaker-filled, download-filled, shield-check-filled, and the search field to search-filled (pages/settings/nav.slint)
- [P3][fixed] The sidebar group labels "GAME", "DATA" and "APPLICATION" are 3–4px low (552/731/865 against 548/727/862). The nav rows below them are 1–2px low ("Motion & sound" 504 against 502, "Downloads" 684 against 682). The labels are also medium where the mockup's are semibold → pull the group labels up 4px and set weight 600 (pages/settings.slint sidebar layout, nav.slint)
- [P3][fixed] The active nav pill spans x 105–435. The mockup's spans 107–437, so it is 2px left (nav.slint, or the x of its parent)
- [P3][fixed] Value-button and dropdown fill is a cool near-black (#1E2126-ish). The mockup's is a slightly warmer, lighter #2A2826-ish with a soft border, so the controls read as "holes" rather than raised chips (settings/controls.slint, settings_more/common.slint)
- [P3][left: owner-taste panel vignette; the panel is one shared surface, and a gradient would change every settings page] The content panel is flat. The mockup's panel has a subtle warm vignette that gets lighter toward the bottom right, so the render looks flatter and colder (pages/settings.slint panel / SettingsStyle.panel)
- [P3][left: header cog lives in chrome/**, outside settings-shared] The header gear at 1322,43 renders as a solid flower or hex blob with no visible hole at 1x. The mockup's cog has a clear centre hole and square teeth (icons/settings*.svg, chrome header)

## 37-settings-appearance.png
- [P2][fixed] The theme preview's "Launch" button content is crammed to the right. The play icon is at x=615 and the text at 633–689, leaving 50px empty on the left and 16px on the right. The play glyph is 14px and the text 16px/600. The mockup centres the group: play icon of about 16px at x≈585 and "Launch" in 18px bold at 615–676. Round 1 looked centred, so this has REGRESSED → Image x 22px, width/height 16px, Text x 52px, 18px/700 (pages/settings/theme.slint:19–20)
- [P3][fixed] The preview image has a 1px light outline (rgba white about 15%). The mockup shows no border on the preview card, only a radius → drop the border (pages/settings/theme.slint)
- [P3][fixed] The tab underline sits at y≈293, only about 6px under the tab label. The mockup's is at y≈299–300 (about 12px gap), and the active label there is bolder (700 against 600) → underline y 46px, active weight 700 (pages/settings/appearance.slint:20)
- [P3][fixed] The dropdown chevrons on "Custom" and "Medium" are thin and centred (see shared)

## 38-settings-wallpapers.png
- [P2][left: vx-ui-shell tour, requested in requests-shared.md] The bell unread dot is missing on this state only (37 and 39–53 have it), and the mockup shows a teal dot here. The tour state 38 probably resets has-unread when it swaps the wallpaper and accent → set has-unread in the 38 state as well (crates/vx-ui-shell/src/tour_settings.rs)
- [P2][fixed] The selected-wallpaper badge is a 20px filled teal circle with a hairline 12px tick that is barely visible. The mockup's is an about 24px teal disc with a bold dark check (stroke of about 3px), centred at 1384,793 against 1381,792 in the render → use circle-check-filled.svg at 24px, or a heavier check of about 14px (pages/settings/wallpaper-card.slint:35)
- [P3][fixed] The tab underline sits about 6px higher than the mockup's (y 293 against 299). The tabs are 1–3px off: "Wallpapers" starts at x=625 against 622, "Presets" at 764 against 766 (pages/settings/appearance.slint:14–20)
- [P3][left: owner-taste panel alpha] The panel is more opaque than the mockup's. The mockup's panel lets a faint teal and aurora tint through, while the render is neutral black (SettingsStyle.panel alpha). This is an owner-taste item, so keep it low priority

## 39-settings-presets.png
- [P3][fixed] The row dividers are 2px high (412/509/606/703/800 against 414/511/608/705/802) (settings/presets.slint row heights)
- [P3][fixed] The button labels are 16px against the mockup's 17px (see shared). Otherwise this page matches; the round-1 teal P1 is fixed

## 40-settings-interface.png
- [P3][fixed] Only the shared items apply (row label size, chevrons, nav icons). The layout and y positions match the mockup within 1px

## 41-settings-home-startup.png
- [P3][fixed] Only the shared items apply. The toggles now match the mockup (size, knob, inset)

## 42-settings-motion-sound.png
- [P3][fixed] Only the shared items apply. The slider, toggles and "Play sound" match

## 43-settings-launcher.png
- [P2][fixed] The title "Launcher" is 32px, 9px wider than the mockup's (see shared, content.slint:22)
- [P3][left: the 1px offset comes from the settings page origin (vx-ui-slint pages/settings.slint); both toggle grids are 842-890 in their own content] The settings_more rows put labels at x=520 and toggles at 1362–1410, while pages/settings puts them at 521 and 1363–1411. That 1px jump shows when you switch pages → use one inset for both modules
- [P3][fixed] The chevron on "Instance and version" is thin and centred (see shared)

## 44-settings-java.png
- [P2][fixed] The "Detected runtimes" heading is too large: it spans 520–736, against 519–716 in the mockup (24px against about 22px), and sits 2px high (y 511 against 513) → 22px (settings_more/java.slint:30)
- [P2][fixed] The runtime name "OpenJDK 21" is 22px/600, so it reads larger and lighter than the mockup's (596–726 against 595–718). The mockup's is about 21px/700 → 21px, weight 700 (java.slint:12)
- [P2][fixed] The subline slashes are OVER-CORRECTED. "Launcher  /  x86_64" now has about 16px around each slash and ends at x=773, against 763 in the mockup, where each gap is about 9px. The subline is also 18px where the mockup's is about 17px → single spaces with thin padding, 17px (java.slint:13 and the subtitle string in the controller)
- [P3][fixed] "Installed" is regular weight at 17px, with its right edge at 1410. The mockup's is 500 weight and slightly larger, ending at 1408 → 18px/500 (java.slint:14)
- [P3][left: accepted art gap, runtime furnace art] art: the runtime icon is the generic outline chip in an amber-tinted tile, where the mockup has a 3D furnace block (known accepted gap)

## 45-settings-downloads.png
- [P2][fixed: 18.5px; the render is within 2px of the mockup width] The hint "Fewer parallel downloads can help on slower connections." is still too small: it ends at x=961 against 1030 in the mockup (16px against about 18px). Round 1 marked this [fixed], but it is not → 18px, colour #A8A8AE (settings_more/downloads.slint:16)
- [P2][fixed] The selected-option check is still a thin tick of about 12px. The mockup's is a bolder check of about 16px with a stroke of about 2.5px, sitting about 3px above the text centre (downloads.slint menu)
- [P3][fixed] The menu option labels are at x=1149 against 1151, and the rows are 2–3px low (540/588/635 against 538/585/632) (downloads.slint:20)
- [P3][fixed] The title is 32px (see shared). The "Ask me" dropdown and "6" box are 2px low (y 479 against 477, 385 against 384)

## 46-settings-storage.png
- [P2][fixed] "72.4 GB used by VortexMC" is too large: it spans 520–834, against 519–805 in the mockup (about 26px against 24px bold) → 24px (settings_more/storage.slint)
- [P3][fixed] The rows are about 2px low throughout (433/525/616/707/798/889 against 431/523/614/705/796/888)
- [P3][fixed] The title is 32px (see shared)

## 47-settings-security-privacy.png
- [P2][fixed] The status icon is still an outline shield with a check, about 30px wide, at 530–559. The mockup's is a filled green shield with a white check, about 27px, at 528–555, and about 3px higher. shield-check-filled.svg is in icons/ now, so this is just an asset swap → Icons.shield-check-filled, 28px, colorize #5FD18A (settings_more/security.slint)
- [P2][fixed] The title "Security & privacy" ends at x=805 against 787 (32px, see shared)
- [P3][fixed] The rows are 1–2px low (424/524/624/724/824 against 423/523/622/722/822)

## 48-settings-updates.png
- [P2][fixed] The status line is misaligned. The icon is an about 30px disc with a hairline dark tick, where the mockup's is about 34px with a bold check. The text "VortexMC is up to date" starts at x=570 against 590, so it is 20px too far left: the icon-to-text gap is about 14px against about 28px in the mockup → icon 34px, text x +20px, heavier check (settings_more/updates.slint)
- [P3][fixed] "Last checked / Today, 16:42" is about 18px (it ends at 779), while the sibling labels on the same page render at 20px. The mockup draws it at the same size as the row labels (it ends at 800) → use the row label style (updates.slint)
- [P3][fixed] The title is 32px (see shared)

## 49-settings-about.png
- [P3][fixed] The "VortexMC" wordmark is about 1–2px too large (520–735 against 519–727) and 2px low → about 42px (settings_more/about.slint:7)
- [P3][left: chip text 1px, platform label spacing kept as it was] The "Linux / x86_64" chip text is about 1px smaller than the mockup's. The title is 32px (see shared)

## 51-settings-tab-order.png
- [P2][fixed] The up and down chevrons are thin, small glyphs centred on the row (y≈400). The mockup's are bolder glyphs of about 14px, about 4px higher (y≈396) → heavier chevron and y 9px (pages/settings/tab-order.slint:23/27)
- [P2][fixed] The toggles are at x 1363–1411. The mockup's sit 4px further left (1359–1407), so the right edge does not line up with the divider end in the mockup's way. This is the only page where the toggle is not at the mockup x (tab-order.slint row layout)
- [P3][fixed] The heading "Tab order and visibility" is too large (521–787 against 519–770, about 24px against 22px) (tab-order.slint:41)
- [P3][fixed] The drag-handle bars are centred on the text, where the mockup's sit about 3px higher. The handle in the mockup is also lighter and thinner (tab-order.slint)

## 52-settings-audit-log.png
- [P3][fixed] The "Audit log" heading is now about 1px too SMALL (520–625 against 519–630). It is the opposite of the "Detected runtimes" and "Tab order" headings, so the section heading size differs across 44/45/51/52/53 → one heading size of 22–23px/700 for all of them (settings_more/audit.slint:24)
- [P3][fixed] The event rows are 2px low (476/554/632/710/788 against 474/552/630/708/786) and the labels are 20px against about 19px (see shared)
- [P3][fixed] The timestamps' right edge is at 1405 against 1403, and they are greyer (#9A9AA0) than the mockup's light grey (#C8C8CC) (audit.slint)
- [P3][fixed] The search icon is an outline magnifier; the mockup's is filled (search-filled.svg exists). The chevron on "All events" is thin (see shared)
- [P3][fixed] The title "Security & privacy" is 32px (see shared)

## 53-settings-usage.png
- [P2][fixed] The legend markers are 10px CIRCLES whose centres sit about 4px BELOW the label's text centre (dot y≈461 against text centre 457). The mockup uses rounded SQUARES of about 14px (radius about 3px), vertically centred on the label. The round-1 note asked for circles, which was a mistake there; the mockup is clearly rounded squares → 14x14, border-radius 3px, centred on the label (settings_more/usage.slint)
- [P2][fixed] The values ("41 GB" …) are bold at about 15px and look small. The mockup's are bold at about 18px (with "41 GB" spanning 1359–1408 against 1367–1410 in the render) → 18px/700, right edge 1408 (usage.slint)
- [P3][fixed] The "Disk usage" heading is about 1px too small (520–648 against 519–655) (usage.slint:43)
- [P3][fixed] The bar is now right: the segments fill the track with gaps (fixed). The trash segment matches

## live/settings.png
- [P2][fixed] The theme preview's "Launch" button has the same right-crammed play and text as tour 37. In round 1 the live render had it centred, so this is a regression (theme.slint:19–20)
- [P3][fixed] All three round-1 live issues are fixed: the backdrop and preview now agree on Lakeside, the panel is near-opaque, and the greeting says "Hello, Pablo"
- [P3][left: seeded home has no unread notifications, acceptable as data] No bell unread dot, but the seeded home has no unread notifications, so this is acceptable as data
- [P3][fixed] Otherwise identical to tour 37: the shared items apply (outline nav icons, 20px labels, thin chevrons, tab underline 6px high)

## Summary
1. The Launch button in the theme preview REGRESSED (play and text crammed right, text too small) on both tour 37 and live. Several round-1 [fixed] claims are not true in the renders: the 45 hint size, the 45 menu check, the 47 filled shield and the settings_more chevrons. The 38 tour state has lost its bell unread dot.
2. Type scale drift: settings_more titles are 32px where pages/settings uses 30px. Section headings range from about 21px to 26px across 44/45/46/51/52/53, and row labels are 20px where the mockup uses about 19px. Each page looks "almost right but heavier".
3. Leftover icon and layout polish: the filled icons now exist but are unused (nav, search, security shield). The 48 status line is 20px too far left with a small icon, and the 53 legend markers are offset circles instead of centred rounded squares. The 44 subline slashes are over-spaced, and the 51 chevrons and toggles are 4px off.
