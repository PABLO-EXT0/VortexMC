# Findings — batch d (settings tour 37–49, 51–53 + live/settings.png)

Measured against /home/user/mockups/Linux/<NN>-*.png at 1920x1080. Owner decisions (vortex logo, amber default, accent-follows-wallpaper on 02/03/38, OS caption buttons, data text, About demo row removed) are not flagged.

## Shared across every settings page (listed once, applies to 37–53)
- [P1] Accent colour (39–53): every page after the Wallpapers tour state renders the aurora teal (#7FE3D8-ish) accent (active nav row, tab underline, toggles, sliders, storage bar, header gear, dropdown check) while the backdrop has gone back to Lakeside. Mockups 39–53 are amber #FFBC79. The tour sets match-accent=true + selected="aurora" and never restores, so the selected wallpaper ("aurora"), the visible backdrop (lakeside) and the accent disagree → restore amber/lakeside after state 38, and check that the real app recomputes Tokens.accent when the wallpaper changes while match-accent is on (crates/vx-ui-shell/src/tour_settings.rs; crates/vx-ui-shell/src/lib.rs:111/157) → [left: shared agent, tour accent leak]
- [P2] Section headings use the wrong font: "Rotation library", "Detected runtimes", "Network", "Tab order and visibility", "Audit log", "Disk usage", the About "VortexMC" wordmark, and page titles on the settings_more pages ("Downloads", "Security & privacy" with a Space Grotesk "y" and "&") use Space Grotesk. The mockups use Inter Bold everywhere → font-family "Inter", weight 700 (pages/settings/wallpapers.slint:16, settings/tab-order.slint:41, settings_more/content.slint:22, java.slint:30, downloads.slint:12, audit.slint:24, usage.slint:43, about.slint:7) → [fixed]
- [P2] Dropdown value text is centred in the control. The mockup left-aligns it at about 20px inset (e.g. "Custom" starts at x=1218 in the mockup but is centred around x=1291 in the render) → horizontal-alignment left, x 20px (pages/settings/controls.slint:39; settings_more/common.slint:16) → [fixed]
- [P2] Dropdown chevron: in settings_more (43, 45, 52) the chevron sits about 4px below the text's vertical centre and is a thin 10px glyph. The mockup's is a bolder 14px chevron, optically centred and slightly high (about 3px above centre) → align with the text centre, use the heavier icon (settings_more/common.slint) → [fixed]
- [P2] Content panel surface differs between pages. Pages 37–42 and 51 (pages/settings) use #14161AE0 and read too see-through (mountains and water are clearly visible behind rows: 37, 38). Pages 43–49, 52 and 53 (settings_more) use opaque flat #14161A, which looks cold and blue-black. The mockup is one consistent near-opaque warm-dark surface with a faint amber radial glow at the top right → share one panel style across both modules (pages/settings.slint:26/52, settings_more/style.slint:3) → [fixed]
- [P2] Two different toggle components. pages/settings (41, 42, 51) uses a 48x28 track with a 24px knob and 2px inset, so the knob looks swollen. settings_more (43, 48) uses a 48x24 track with an 18px knob and a brown (#29221C) "on" knob. The mockup's toggle is about 48x26 with a 20px near-black knob and about 3px inset on every page → one shared toggle (settings/controls.slint:68–80, settings_more/common.slint:48–50) → [fixed]
- [P2] Value buttons and dropdowns are about 3px narrower and sit 3px further left: right edge at x≈1407 against 1410 in the mockup. The content panel's right edge is at about 1449 against 1451, and the left sidebar's right edge at about 456 against 458 → widen the panels by 2px and the controls by 3px (pages/settings/style.slint control-left, settings_more/style.slint) → [fixed]
- [P2] Sidebar group labels (PERSONALIZATION/GAME/DATA/APPLICATION) render about 1px smaller, regular weight and greyer. The mockup's are 14px semibold at higher contrast: "PERSONALIZATION" spans 118–249 in the render against 121–259 in the mockup (pages/settings/nav.slint) → [fixed]
- [P2] All sidebar content is about 3px left of the mockup: labels at x=118 against 121 and item text at 170 against 171–172. Lower rows drift up: "About" at y=949 against 951 and "Storage" at 769 against 771 (pages/settings/nav.slint) → [fixed]
- [P3] Sidebar and search icons are thin outline (Lucide-style) glyphs. The mockup uses filled Material-style glyphs (filled palette, dashboard, home, speaker, shield-check, download arrow). The difference is visible on every page → filled set (pages/settings/nav.slint, icon assets) → [left: filled glyph set is in icons/, shared; requested]
- [P3] Active nav row tint is noticeably more saturated and orange-brown than the mockup's subtle #3A2E24-ish (37). Under teal it becomes a bright teal slab (39–53) (pages/settings/nav.slint) → [fixed]
- [P3] Body/row labels and button labels render in regular (400) weight. The mockup uses medium (500), so every label looks thinner and lighter (pages/settings/controls.slint:166, settings_more/common.slint:16) → [fixed]
- [P3] Search placeholder "Search settings": the text starts at x=168 against 171, and the magnifier is an outline circle instead of the filled Material search icon → [fixed: text at x 171; outline icon left, see shared #2]
- [P3] Header: the bell has no orange unread dot (the mockup has one on every settings state). The gear icon renders as a puzzle/flower shape rather than a standard cog → [left: header chrome is shared]

## 37-settings-appearance.png
- [P2] Theme preview "Hello, Pablo" is about 28px. The mockup's is about 24px semibold, and the card text block is cramped as a result (pages/settings/theme.slint) → [fixed]
- [P2] Dropdowns "Custom" and "Medium" are centred (see shared) → [fixed]
- [P3] The play glyph in the preview's Launch button is about 2px lower and larger than in the mockup → [fixed]
- [P3] Panel see-through: water reflections are visible behind the Backdrop blur and Restore rows. The mockup's panel there is solid dark → [fixed]

## 38-settings-wallpapers.png
- [P2] Wallpaper card captions (dot plus name) sit at y≈778, only 14px under the thumbnail. The mockup's are at y≈796, a 32px gap → move captions down about 18px (pages/settings/wallpaper-card.slint) → [fixed]
- [P2] The selected check is at y≈777 against 793 in the mockup, moved up together with the caption → [fixed]
- [P2] The selected card (Aurora) has a 2px accent outline round the thumbnail. The mockup shows no outline, only the check → remove the border or make it far subtler → [fixed]
- [P2] "Rotation library" is in Space Grotesk (see shared) → [fixed]
- [P3] Caption names are regular weight and about 1px smaller. The mockup's are medium 18px → [fixed]
- [P3] The check badge is a small filled teal circle with a dark tick. The mockup's is an about 20px circle outline-check, which reads larger → [fixed: 20 px badge; outline-check glyph left, needs icon]
- [P3] Panel transparency makes the mountains and lake fully legible behind the toggle row, which reduces contrast → [fixed]

## 39-settings-presets.png
- [P1] Teal accent on the Lakeside wallpaper (tab underline "Presets", active nav, gear). The mockup is amber (see shared) → [left: shared agent, tour accent leak]
- [P2] The "Custom" dropdown is centred. The mockup left-aligns it → [fixed]
- [P3] Button labels ("Lakeside", "Save preset", "Import", "Export", "Open folder") are regular weight. The mockup's are medium → [fixed]

## 40-settings-interface.png
- [P1] Teal accent (see shared) → [left: shared agent, tour accent leak]
- [P2] All five dropdowns (VortexMC, Top tabs, Comfortable, Inter, Integrated) are centred. The mockup left-aligns them, so the column of values looks ragged against the left-aligned mockup → [fixed]
- [P3] "12 px" stepper looks identical to a button, with no visible -/+ affordance until hover; the mockup matches, so this is acceptable but worth noting for discoverability → [left: matches mockup, no change]

## 41-settings-home-startup.png
- [P1] Teal toggles and active row (see shared) → [left: shared agent, tour accent leak]
- [P2] Toggle knob is 24px with 2px inset (see shared). The "Track cursor outside window" off-knob is a large white disc → [fixed]
- [P2] The "Active account" dropdown is centred → [fixed]
- [P3] "Manage skins" and "Edit link" button labels are regular weight → [fixed]

## 42-settings-motion-sound.png
- [P1] Teal toggle and slider (see shared) → [left: shared agent, tour accent leak]
- [P3] The volume slider track is about 1px thinner and its knob slightly larger than the mockup's → [left: not measured, within 1 px]
- [P3] The "Play sound" button label is regular weight → [fixed]

## 43-settings-launcher.png
- [P1] Teal accent (see shared) → [left: shared agent, tour accent leak]
- [P2] The panel is opaque flat #14161A, a different surface from 37–42 directly before it. Switching between Interface and Launcher visibly changes the panel colour and translucency → [fixed]
- [P2] The toggles here are a different, smaller component than on 41/42, and the "on" knob is brown (#29221C) instead of near-black → [fixed]
- [P2] In the "Instance and version" dropdown the text is centred and the chevron sits about 4px low (y≈742 against a text centre of 740). The mockup is left-aligned at x=1151 with its chevron at y≈737 → [fixed]
- [P3] The rows are all 2px lower than in the mockup (310 against 308, …, 740 matches) → [fixed]

## 44-settings-java.png
- [P2] Runtime icons are a generic outline "chip" glyph in a dark rounded tile. The mockup uses a 3D pixel-art block icon (grey and orange furnace/block) with a tinted tile, so the render reads as placeholder art (settings_more/java.slint) → [left: per-item art, owner says leave icons]
- [P2] The runtime rows are about 13–16px too high: "OpenJDK 21" at y=571 against 584, its subline at 603 against 614, "Installed" at 582 against 598. "OpenJDK 17" is at 685 against 698 → [fixed]
- [P2] "Detected runtimes" is in Space Grotesk and set too wide (see shared) → [fixed]
- [P3] The subline "Launcher / x86_64" has tight slashes. The mockup spaces them ("Launcher  /  x86_64", about 12px each side), and the 21 and 17 rows render with different spacing again → [fixed]
- [P3] "Installed" is about 1px larger and greener than the mockup's muted #7FD49A → [fixed]

## 45-settings-downloads.png
- [P1] Teal accent on the selected option and check (see shared) → [left: shared agent, tour accent leak]
- [P2] "Downloads" title and "Network" heading are in Space Grotesk. "Network" has an odd wide "N" and "w" → [fixed]
- [P2] The selected-option check in the menu is a tiny 8px tick. The mockup's is a bold 16px check → enlarge it (settings_more/downloads.slint or common menu) → [fixed]
- [P2] The "Ask me" dropdown is centred with a low chevron (see shared) → [fixed]
- [P3] The hint "Fewer parallel downloads can help on slower connections." renders about 1px smaller (ends at x=987 against 1030 in the mockup). It should be 16px muted → [fixed]
- [P3] Menu option labels are regular weight. The mockup's are medium → [fixed]

## 46-settings-storage.png
- [P1] The usage bar fill and active row are teal (see shared) → [left: shared agent, tour accent leak]
- [P2] "286 GB free on disk" sits at y≈304, 4px above the "72.4 GB used by VortexMC" baseline (308). It should share the baseline → [fixed]
- [P3] "72.4 GB used by VortexMC" is semibold. The mockup's is bold → [fixed]
- [P3] The usage bar is about 1px thinner → [fixed]

## 47-settings-security-privacy.png
- [P1] Teal accent (see shared) → [left: shared agent, tour accent leak]
- [P2] The "All protections active" status icon is a teal outline shield with no check. The mockup's is a filled green (#5FD18A) shield with a white check mark, the success state → use the filled shield-check in green (settings_more/security.slint) → [fixed: green check shield; filled shield asset left]
- [P2] The "Security & privacy" title is in Space Grotesk. The "y" and "&" glyphs are visibly different from the sidebar's Inter → [fixed]
- [P3] Button labels are regular weight → [fixed]

## 48-settings-updates.png
- [P2] The "VortexMC is up to date" icon is a thin outline green circle-check. The mockup's is a filled green circle with a dark check (settings_more/updates.slint) → [fixed: filled green check]
- [P2] "Last checked / Today, 16:42" renders as muted grey 17px with tight slashes. The mockup shows it in primary white 18px medium with spaced " / " (about 14px gaps) → treat it as a row label, not a hint → [fixed]
- [P1] Teal toggle (see shared) → [left: shared agent, tour accent leak]
- [P3] "VortexMC is up to date" is about 7px narrower (ends at x=852 against 859), a lighter weight → [fixed]

## 49-settings-about.png
- [P2] The "VortexMC" wordmark is in Space Grotesk 44px. The mockup's is Inter Bold about 44px → [fixed]
- [P3] "Desktop launcher / Rust + Slint" and the "Linux / x86_64" chip have tight slashes. The mockup spaces them widely ("Desktop launcher   /   Rust + Slint") → [fixed]
- [P3] The "Linux / x86_64" chip is 3px narrower and further left, like all controls → [fixed]
- (The "Background tasks / Run 5 s demo" row is missing; this was intentionally removed as owner decision 6, so it is not flagged)

## 51-settings-tab-order.png
- [P2] The Home row's toggle is drawn at 50% opacity, as disabled. The mockup shows it fully on in accent → if Home must stay visible, show it on at full colour with a lock or tooltip, not as a washed-out control that looks broken (pages/settings/tab-order.slint, controls.slint:75) → [fixed]
- [P3] The Home "up" chevron and Horizon "down" chevron are dimmed. This is logically right, but the mockup shows all chevrons at full white, so keep the dimming subtler (about 60%, not about 25%) → [fixed]
- [P2] The "Tab order and visibility" heading is in Space Grotesk → [fixed]
- [P3] The drag-handle icon is larger (about 18px wide, thicker bars) than the mockup's light 16px three-bar → [fixed]
- [P3] Row labels (Home…Horizon) are regular weight. The mockup's are medium → [fixed]
- [P1] Teal toggles (see shared) → [left: shared agent, tour accent leak]

## 52-settings-audit-log.png
- [P2] The last event row ("Imported Cherry Grove") has no bottom divider. The mockup has one at y≈826 before "Clear audit log" (settings_more/audit.slint) → [fixed]
- [P2] Timestamps are right-aligned to x=1407, 4px right of the mockup's 1403, and render about 1px larger → [fixed]
- [P2] Search field: the placeholder starts at x=562, only 8px after the icon. The mockup's starts at 572 (about 18px gap), and its icon is a filled magnifier → [fixed]
- [P2] The "All events" dropdown chevron sits low (see shared) → [fixed]
- [P3] The "Audit log" heading and "Security & privacy" title are in Space Grotesk → [fixed]
- [P3] "Clear audit log" is regular weight. The mockup's is medium salmon (#F08A7A) → [fixed]
- [P1] Teal accent (see shared) → [left: shared agent, tour accent leak]

## 53-settings-usage.png
- [P2] The stacked usage bar does not fill the track. The segments end at about x=1390, leaving a dark rounded stub to 1407. The mockup's segments fill all 889px, with 2–3px gaps and a tiny trash segment at the end → recompute the segment widths against the full width (settings_more/usage.slint) → [fixed]
- [P2] Bar segment shape: the render's bar is one pill with square inner joins. The mockup has individual 2px-radius segments with visible 3px gaps → [fixed]
- [P3] Legend markers are 12px squares. The mockup uses 12px circles → [fixed]
- [P3] Values ("41 GB", …) are medium 18px. The mockup's are bold 16px, right edge at 1408 → [fixed]
- [P1] The first segment and Instances marker are teal instead of amber (see shared) → [left: shared agent, tour accent leak]
- [P3] The "Disk usage" heading is in Space Grotesk → [fixed]

## live/settings.png
- [P2] The Theme preview card shows the Lakeside image while the actual backdrop is the windmill/wheat wallpaper. The preview should show the active wallpaper, but it shows `wallpaper_selected`, which disagrees with what is displayed (crates/vx-ui-settings/src/controller.rs:266 set_theme_preview; check how the shell picks the backdrop) → [left: shell backdrop reads the id as a path; shared request #1]
- [P2] The glass panels over a bright daytime wallpaper are too transparent. The wheat field and windmill read straight through the sidebar and content panel (rows at 650–900 have wheat texture behind the text), so the text contrast is weaker than in the mockup → raise the panel alpha (glass intensity 72% should not mean 72% transparent) (pages/settings.slint:26/52) → [fixed: panel alpha F2]
- [P2] The dropdowns "Custom" and "Medium" are centred (see shared) → [fixed]
- [P3] The search field and value-button backgrounds are near-black opaque (#101216) and look like holes in the glass panel. The mockup uses a slightly lighter translucent #FFFFFF08 fill → [left: not changed, check against mockup first]
- [P3] Otherwise matches tour 37. Amber accent is correct here, which confirms the teal on 39–53 is a tour/state leak → [left: confirmation note only]

## Summary
1. The accent is stuck on aurora teal for every settings page after 38 (39–53), while the backdrop is Lakeside: selection, backdrop and accent are out of sync, and the live preview also shows the wrong wallpaper.
2. The two settings modules (pages/settings and settings_more) differ visibly: panel surface (translucent vs opaque), toggle size and knob colour, dropdown chevron placement, and Space Grotesk headings where the mockup uses Inter Bold.
3. There are recurring layout drifts: dropdown values are centred instead of left-aligned, controls are 3px narrow and to the left, wallpaper captions are 18px too high, Java runtime rows are 13–16px too high, the usage bar does not fill its track, and status and runtime icons use placeholder outline glyphs where the mockup has filled or pixel-art icons.


## Added by the settings fix agent
- [P2] Live Settings preview says "Welcome", not "Hello, Pablo". The header shows Pablo, but the settings controller gets no active account from list_accounts in the seeded home (crates/vx-ui-settings/src/controller.rs:100). [left: needs a check of the accounts list shape in vx-game; not changed]