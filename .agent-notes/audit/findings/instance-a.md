# Instance-a: mockups 26, 27, 28, 29, 30, 54 (Linux)

Before renders: .agent-notes/audit/before/<NN>-*.png. After renders: .agent-notes/audit/after/<NN>-*.png.
Measurements: text and element bounding boxes compared with the mockup in 1920x1080 pixel space (not by eye).

## Findings and status

| # | Mockup | Finding | Status |
|---|---|---|---|
| 1 | 26-30 header | Tab labels 17px, mockup 19.5px (Overview width 77 vs 89). | fixed (now 126..213 vs 126..214) |
| 2 | 26-30 header | Tab x positions off by 1 to 4 px (Saves, Diagnostics, Settings). | fixed (within 1 px) |
| 3 | 26-30 header | Tab text sat 3 px low. | fixed |
| 4 | 26-30 header | Active underline 2 px, mockup 3 px; width 87 vs 90. | fixed |
| 5 | 26-30 header | Launch label and play glyph were one centred string; mockup has the glyph at x 1288 and the label at x 1331. | fixed |
| 6 | 26 | "Open health" button 2 px high and 1 px left. | fixed (exact match) |
| 7 | 26 | Header cover is the ✦ placeholder tile; mockup shows the instance cover art. | left: fixture has no cover file; live path now loads `cover` from the bridge |
| 8 | 27-29 | Content tab labels 17px, mockup 19.5px. Underline 2 px, mockup 3 px at y 406. | fixed |
| 9 | 27-29 | Row version text "1.4.2 · 1.21.4"; mockup "v1.4.2 / 1.21.4". | fixed here (shell formats the row detail) |
| 10 | 27-29 | First row had no top divider at y 645. | fixed |
| 11 | 27-29 | Row separators at +110 px; mockup pitch is 112 with the line at the bottom of each row. | fixed |
| 12 | 27-29 | Row name and detail 2-3 px high. | fixed (within 2 px) |
| 13 | 27-29 | Row action icons were ▣ ▤ glyphs; mockup has folder, info and trash. | fixed: folder and trash drawn from rectangles, info kept as ⓘ |
| 14 | 27-29 | "Installed / 3" in Space Grotesk, mockup Inter with wide spacing. | fixed |
| 15 | 27-29 | Runtime dropdown read "Horizon"; mockup "Horizon native". | fixed |
| 16 | 27-29 | Row thumbnails are diamond/hatched placeholders; mockup has per-item art. | left: needs icon files from the instance data. Thumbnails now bound through `item-thumbnails`. |
| 17 | 29 | Fixture: Evening Mist disabled; mockup enabled. | fixed (fixture) |
| 18 | 30 | Build profile menu drawn under the divider and row lines (translucent). | fixed: opaque background, drawn last |
| 19 | 30 | Menu text 15px, check 15px, rows 47 px apart with 2 px offset. | fixed (measured within 2 px) |
| 20 | 54 | Detail labels centred, mockup left-aligned at x 125. | fixed |
| 21 | 54 | Subtitle "Horizon / 1.4.2"; mockup "Horizon native / 1.4.2". | fixed (horizon mods use the native label) |
| 22 | 54 | Detail text 17px, mockup 18px. | fixed |
| 23 | 54 | "Open folder" and "Remove mod" 15px, mockup 17px; Remove mod right edge 1430 vs 1422. | fixed |

## Left, not in this page's files
- Window chrome and nav: mockups show "Instances" active in the top nav, the "Pablo" account chip and the notification dot. The shell renders "Sign in" and no active tab. Owner: chrome/app.slint. Request filed.
- Wallpaper: the mockup background is a different wallpaper for the instance pages. Owner: home/background. Not changed.
- Cover art and item thumbnails: placeholder glyphs until the bridge provides icon files.

## Live data (normal runs, not tour)
- `show_live` loads the open instance through InstanceController::load (get_instance, list_mods/packs_view, horizon_native_view, check_health). Placeholder fixtures only run in tour mode.
- Wired on InstanceState: launch (InstanceIntent::Launch), retry, toggle-item (ToggleHorizonMod / ToggleMod / TogglePack), open-folder, export-content, check-updates, select-profile (SetBuildProfile), join-server (launch_instance with address), launch-safe-mode, open-finding-content, set-appearance-preset and save-java-options (update_instance), plus appearance preset list (list_appearance_presets).
- Not verified in a live run: there is no bridge with a real instance in this container (network to Mojang/Modrinth is blocked). Compile and unit tests pass; the live path is untested.
