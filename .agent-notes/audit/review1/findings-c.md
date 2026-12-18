# Findings — batch c (Northstar instance pages + live instance-horizon-7f3a21)

Shared across ALL Northstar renders (26–36, 50, 54) — listed once here, not repeated under each page:
- [P2] Instance header breadcrumb: "Horizon / 1.21.4" has tight single-space separators → mockup uses "Horizon  /  1.21.4" (~10px gap each side of the slash, 1.21.4 ends at x≈388, not 368). The same tight separator is used in mod rows ("v1.4.2 / 1.21.4"), save rows ("12 min ago / Survival"), and diagnostics ("Last check / 12 min ago"). Every "/" meta line is ~10–20px narrower than the mockup. (crates/vx-ui-slint/ui/pages/instance.slint, instance/content.slint, instance_more/saves.slint)
- [P2] Instance tab row (Overview/Content/Saves/Diagnostics/Settings): x positions drift right by +1 to +5px (Content 254 vs 250, Saves 368 vs 363, Diagnostics 462 vs 457, Settings 609 vs 604) and baseline is ~1px high. Positions are hard-coded (`x: 39px … 522px`) instead of laid out from text width. (pages/instance.slint:121)
- [P2] Instance title "Northstar" sits at y≈186 vs 183 and thumbnail at x≈176 vs 175; the title font renders as a geometric display face ("N" with flat tops) instead of the mockup's Inter semi-bold. Same display font is used for "84h 12m", "Instance health", "Details" headings (digits 1/2/3 have different shapes than mockup: flag "1", flat-top "3"). → use the body font (Inter SemiBold) for these headings/stat values.
- [P2] Panel fill is noticeably more transparent than the mockup: forest/tree detail is clearly visible through every card in the render, mockup cards are near-opaque dark (#15171Bish ~92%). Makes text over busy wallpaper less legible. (pages/instance/style.slint panel colour)
- [P3] Header right cluster: icons are thin outline (refresh is a two-arrow cycle, bell outline, download tray) vs mockup's filled/bolder glyphs (single-arrow refresh, filled bell); the unread orange dot on the bell is missing in the tour state. Account chevron heavier than mockup.
- [P3] Card corner radius/borders: mockup cards have a faint 1px light border visible on the top edge; render border is barely perceptible.

## 26-northstar-overview.png
- [P2] Details rows: labels "Minecraft/Loader/…" render ~15px regular vs mockup ~17px medium; values right edge x≈1432 vs 1437 (5px short of the panel's content edge used by the Launch button). (pages/instance/overview.slint)
- [P3] Warning triangle at x≈146 vs 143 and "1 warning" at x≈178 vs 176; row y 659 vs 660.
- [P3] Stat labels ("Time played", etc.) at y≈379 vs 381; stat values 2px high.
- [P3] "Open health" button text weight lighter than mockup semi-bold.

## 27-northstar-mods.png
- [P1] Mod icons are generic orange-diamond placeholders on a grey tile for every row → mockup shows real mod artwork (cube, lantern, chest). All three rows look identical/AI-placeholder. At minimum use distinct per-item art or the project icon when available. (pages/instance/content.slint, item icon)
- [P2] Dropdown chevrons are a filled "▾" glyph at font-size 15 → mockup uses an outline chevron "⌄" (thin V). (pages/instance/dropdown.slint:27)
- [P2] Field labels "Runtime / Base build / Build profile" render ~14px regular grey → mockup is ~16px semi-bold light. 
- [P2] Off toggle (Map Markers): dark knob on dark track, nearly invisible → mockup has a white knob on a grey track. (pages/instance/item_toggle.slint)
- [P2] Mod name font: medium, ~2px larger and different face vs mockup bold Inter; version line ~1px larger.
- [P3] Extra divider line under the last row at y≈980 → mockup has no trailing divider.
- [P3] Sub-tabs "Mods/Resource packs/Shaders" shifted +1–3px right (Mods 126 vs 125, Resource packs 218 vs 216, Shaders 403 vs 401).
- [P3] Secondary button labels ("Export pack", "Check for updates", "Open folder") ~1px smaller and lighter weight than mockup.
- [P3] Info "ⓘ" icon is thinner/lighter than mockup's.
- [P3] "Installed / 3" baseline 2px high (y 602 vs 604).

## 28-northstar-resource-packs.png
- [P1] Same placeholder problem: all three packs use an identical hatched-square glyph → mockup has artwork per pack.
- [P2] "Add resource packs" primary button label is regular weight → mockup semi-bold (all primary buttons in this batch: "Add mods", "Add shaders", "Build mods", "Run check", "Save changes", "Launch" are lighter than mockup).
- [P2] Same dropdown chevron / label weight / off-toggle / separator issues as 27.
- [P3] Trailing divider under last row (y≈980).

## 29-northstar-shaders.png
- [P1] Active sub-tab "Shaders" is CLIPPED: the final "s" is cut by ~2px on the right edge. Cause: hard-coded tab width `w: 75px` too small for the rendered label. → measure text or widen to ≥80px. (pages/instance/content.slint:47)
- [P1] Placeholder sparkle icons for all shaders (identical) → mockup has artwork.
- [P2] Same chevron / label / toggle / separator issues as 27.

## 30-northstar-build-profile.png
- [P2] Open dropdown field still shows the down "▾" glyph and no focused/open border → mockup keeps outline chevron; ideally highlight the open field.
- [P3] Checkmark in the popup is smaller and at x≈789 vs 782 (7px too far right).
- [P3] Popup item text "Performance/Dev/Release" 1px left (608 vs 609) — fine; popup top edge y 528 matches.
- (inherits all 27 issues: placeholder icons, chevrons, off-toggle, trailing divider)

## 31-northstar-worlds.png
- [P2] Sub-tabs spaced too tight and drift left cumulatively: Screenshots 229 vs 231, Servers 379 vs 385, Backups 487 vs 492; baseline y 384 vs 382. (pages/instance_more/saves.slint)
- [P2] "Back up" / "Open folder" buttons have no visible 1px border; mockup has a subtle lighter outline.
- [P3] World name weight: medium vs mockup semibold; meta line separators tight ("12 min ago / Survival").
- [P3] Kebab "⋮" fine. Thumbnails match.

## 32-northstar-screenshots.png
- [P2] Active "Screenshots" tab at x≈226 vs 228 and underline width 116 vs 119; Servers 380 vs 386, Backups 488 vs 493.
- [P3] "Capture 128" spacing: mockup has wider gap "Capture  128"; render single space (data-ish, minor).
- [P3] Same button border / separator issues as 31.

## 33-northstar-servers.png
- [P2] Sub-tab drift: Servers 376 vs 381, Backups 486 vs 494 (8px left). Underline under "Servers" 376–447 vs 381–456.
- [P3] Same separator/button border issues.

## 34-northstar-backups.png
- [P2] Sub-tab drift: Servers 376 vs 382, active "Backups" 484 vs 489; underline 484–563 vs 489–570.
- [P3] Same separator/button border issues.

## 35-northstar-diagnostics.png
- [P1] Active "Diagnostics" instance tab is CLIPPED: last "s" cut ~2px (hard-coded `w: 109px`). Also visible in live diagnostics render. (pages/instance.slint:121)
- [P1] Warning row icon is a generic blue square placeholder → mockup shows the Map Markers chest artwork (same icon as in the mods list).
- [P2] "1 warning" title at y≈386 vs 389; "Last check / 12 min ago" 2px high and separator tight.
- [P2] Warning text block: title at y 664 vs 662, body 691 vs 692 — fine; but body width/wrap OK. Body font ~1px larger.
- [P3] "Launch safe mode" button has no border; label weight lighter.
- [P3] "Warnings 1" sub-tab y 567 vs 568.

## 36-northstar-settings.png
- [P2] Row dividers extend to x≈1440, 8px past the right edge of the value fields (1432) → mockup dividers end at 1432 aligned with fields. (pages/instance_more/settings.slint)
- [P2] Window size field renders as three spaced pieces "1280  ×  720" (wide gaps) → mockup "1280 × 720" single tight string. "6144  MB" also has a double gap.
- [P2] "Delete instance" is regular weight → mockup semi-bold.
- [P3] Dropdown chevrons tiny (~8px) vs mockup ~12px outline chevron.
- [P3] Row labels ~1px larger than mockup.

## 50-northstar-ignored-warnings.png
- [P1] ACCENT IS TEAL/CYAN (Launch button, active nav "Instances", active tabs, underline) → must be amber #FFBC79. The wallpaper-follow accent from tour states 02/03/38 leaked into this state (state not reset between tour shots, or accent not restored). Same in 54.
- [P1] Ignored-warning icon is a hammer glyph on a purple tile placeholder → mockup shows anvil-style pack artwork.
- [P3] "Restore warning" button right edge x≈1434 vs 1437; no border.
- [P3] Sub-tabs Warnings/Ignored/Check history y 384 vs 385; Check history x 408 OK.

## 54-northstar-mod-information.png
- [P1] Teal accent again (Launch, toggle, active tabs, nav) → amber.
- [P2] Mod icon placeholder is a sparkle "✦" here, but the SAME mod (Terrain Tools) shows an orange diamond in the Mods list (27) — inconsistent placeholders for one item. → use the real icon in both.
- [P2] Subtitle "Horizon native / 1.4.2" ~1px larger and ~5px wider than mockup.
- [P2] "Remove mod" regular weight → mockup semi-bold; x 1316 vs 1310.
- [P3] Header divider runs to x≈1437 vs 1430.
- [P3] Detail values 1px lower than mockup.

## live/instance-horizon-7f3a21-overview.png
- [P1] Details → "Base build" value is BLANK → show "Not set" / "—" or the resolved build.
- [P2] Loader shown as raw lowercase id "horizon" in breadcrumb and Details, "performance" lowercase in Build profile → display names "Horizon", "Performance". (Rust view-model mapping / pages/instance/overview.slint)
- [P2] Instance thumbnail is a flat teal square with no art/initial → generate a proper fallback (gradient + initial or default instance art).
- [P2] "All good" health state leaves a large empty void between status and the "Open health" button (~130px); consider a short line ("No issues found in the last check") like the warning state's description.
- [P3] Green "All good" colour is fine, but the check glyph is thin and misaligned 2px low relative to text.

## live/instance-horizon-7f3a21-content.png
- [P2] Empty state "No mods installed yet" is a lone grey sentence floating in a ~350px empty panel → add an icon + "Add mods"/"Browse Discover" CTA; panel keeps full mockup height (to y 1005) even when empty, leaving a huge void. (pages/instance/content.slint:119)
- [P2] Build profile dropdown shows lowercase "performance"; Base build shows generic "Nightly build" instead of a resolved number.
- [P3] Disabled buttons (Export pack, Prepare game, Check for updates) are very low contrast with no explanation/tooltip — looks broken rather than disabled.

## live/instance-horizon-7f3a21-saves.png
- [P2] Grammar: "1 days ago" → "1 day ago" / "Yesterday" (crates/vx-ui-instance_more/src/lib.rs:274).
- [P2] World thumbnails missing → hatched placeholder glyph on a dark green tile; should use the world's icon.png when present, else a nicer fallback.
- [P3] Large empty area below two rows; panel height fixed at mockup size.

## live/instance-horizon-7f3a21-diagnostics.png
- [P2] "Diagnostics" active tab clipped (same as 35).
- [P2] Empty state "No warnings to review" plain centered text, no icon → add a check icon / reassurance line.
- [P3] "Ignored 0" and "Check history" x shifted +5/+9px vs tour positions because count width changed — tabs are fine but inconsistent with 35.

## live/instance-horizon-7f3a21-settings.png
- [P1] Window size shows "0  ×  0" → should show the effective default (e.g. "854 × 480"/"Game default") instead of zeroes.
- [P2] Same divider overrun (to x≈1440) and wide "×"/"MB" spacing as 36.

## Summary
1. Tour states 50 and 54 render with a teal accent instead of amber (wallpaper accent leaking out of states 02/03/38) — every orange element on those pages is the wrong colour.
2. Every content/warning/world icon is a generic, identical placeholder (diamond, hatch, sparkle, blue square, hammer) and the same mod shows different placeholders on different pages; active tabs "Shaders" and "Diagnostics" are clipped by hard-coded tab widths.
3. Live data leaks raw values: blank "Base build", lowercase "horizon"/"performance", "0 × 0" window size, "1 days ago"; empty states are bare grey sentences in oversized panels.
