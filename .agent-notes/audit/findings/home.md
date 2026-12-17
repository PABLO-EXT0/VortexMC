# Home page audit (mockups 01, 02, 03, 04, 07; 08 is hover-only)

Renders: before/ (first tour run), after/ (after this pass, 01 and 04 only).
Method: tour renders vs /home/user/mockups/Linux, pixel samples and crops (x-positions, colour, scrim falloff).

## Fixed
1. Recent covers missing in tour: fixture used bare file names that do not exist. Now `builtin:<name>` maps to the bundled wallpapers (aurora, cherry-grove, lakeside, tropical-cove, windmill-dusk). Northstar uses lakeside as the nearest match; the mockup cover is not in the repo.
2. Left scrim missing: the mockup darkens the left half (about 0.5 brightness at x=300, 0.93 at x=1500). Added a horizontal gradient over the wallpaper; the bottom gradient now starts at y=400.
3. Nav buttons: centres were 20/62/102 px, mockup 27/62/97. Moved buttons to x 6/41/76.
4. Wallpaper button glyph: was a filled square; mockup shows a framed landscape. Drawn as a bordered frame with a peak.
5. Chevrons ‹ › were 19px and thin; now 26px, weight 600.
6. Hero title weight 700 -> 600 (mockup stroke is lighter, width matches); removed the grey text shadow (not in mockup).
7. Account-type label weight 600 -> 500.
8. "Recently played" weight 700 -> 600.
9. Selected chevron (⌄) sat 8 px low and 4 px left of the mockup; moved up and right.
10. Picker row text x 20 -> 18 (mockup text starts at 132 px abs, was 134); check mark moved 2 px right.
11. Picker position is clamped to the page (never above the top edge or below the bottom) so it cannot open behind the header.

## Left, with reason
- Hero figure (player skin) missing in tour: the fixture has no skin texture. Needs a fixture skin PNG from the owner. Code path is correct (position matches mockup at 113..278 x 175..470).
- Hero status shows account type ("Microsoft") not "Online": kept on purpose. Code comment records this as an owner decision. Mockup says "Online". Needs the owner to confirm.
- Accent colour: mockup uses #FFD277 for Launch, tab underline and picker selection; ours renders #FFBC79. Accent comes from the wallpaper in the shell/appearance code, not from Home files. See requests/home.md.
- Wallpaper per state: 02 (cherry-dusk) and 03 (aurora) render the windmill wallpaper. The shell sets the wallpaper, not Home. See requests/home.md.
- Unselected card icons: mockup shows block icons (lantern, chest, crafting table, ice block). No such assets in the repo; the pentagon glyph fallback stays.
- 04 picker "upward" bug: not reproducible in the tour (picker sits at the mockup position). Clamp added; needs a live check at a small window size.
- Fresh-install sample names: no sample names on the Home live path (fixtures only run when a tour state is set). Non-tour render shows "Loading instances…" then real data. Needs a fresh data folder run to confirm.
- 08 close-hover: not a tour state.

## Status
Not yet re-compared at pixel level after the final changes: 02, 03 and 07 were not re-rendered after the fix pass.
