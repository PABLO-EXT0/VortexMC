# Status: home-discover (findings-a.md)

## Fixed
- [P1] Popup see-through (04 picker, 10–15 Discover menus): menu/picker fills made opaque (#131619FF, #1A1814FF). Verified 04 and 10: no bleed.
- [P1] Live Home no skin hole: dim placeholder slot with user glyph at the skin position; greeting unchanged.
- [P1] Live Home "Offline" with green dot: dot and text are neutral grey when the account type is empty or "Offline".
- [P1] Hero skin shadow: hard pill replaced by three stacked soft ellipses under the feet (shown only with a skin). Re-check on the skin agent's figure.
- [P2] Recently played heading: Inter 26/700 (was Space Grotesk 27/600), moved up 4px.
- [P2] Discover title: Inter 700, 34px (was Space Grotesk 36px), width matches the mockup (125→271 vs 125→273).
- [P2] Discover meta line: spacing around the dot and 15px muted text.
- [P2] Discover toggle off track: cool grey #5A5D66.
- [P3] Install "+" glyph: 18px (was 16), 6px gap before the label. Applies to all DiscoverButton icons.
- [P3] Instance card subtitles: 17px (was 18).
- [P3] "Nature's Compass" fixture: typographic apostrophe.
- [P3] Hello greeting: 56px (was 54), moved up 5px (verified 332→641 vs mockup 330→640).

## Left
- [P1] Hero figure is a flat 2D placeholder, no 3D/hat. Left: skin agent owns the figure rendering.
- [P1] Downloads/Notifications panel translucency and extra dividers: left, panels/ is not in this area. See requests-shared.md.
- [P2] Header underline/bold tab/wordmark, icons, caption maximize, bell dot: left, shared chrome/icons/tour seed. See requests-shared.md.
- [P2] Discover wallpaper zoom/pixelation (09, 16, live/discover): left, app.slint and the shell wallpaper path are shared. See requests-shared.md.
- [P2] Per-item icons on rail, results, downloads, notifications: left by instruction (ItemIcon control being added by a shared agent).
- [P2] Instance card fallback art on live Home (flat slabs): left, depends on the wallpaper/cover fallback path. Not verified in this pass.
- [P2] Discover empty/initial state (live/discover): left. Needs a controller signal to tell offline/error/no-match apart, and a Clear filters action. Only the copy and layout are in my area. Not done in this pass.
- [P3] Rail card x-positions 1–2px off the mockup (gap rounding): left, not verified.
- [P3] Filter menu option weight (medium vs regular), field fill alpha, chevron position: left, not done.
- [P3] Selected card art (sunset cabin vs forest cliffs): left, tour fixture asset.
- [P3] Live Discover fixture defaults (1.21.1 / Fabric): left, state.slint defaults. Owner should confirm "Any" vs fixed.
- [P3] Open-trigger border/chevron on Discover (10): left, deliberate enhancement; differs from mockup.
