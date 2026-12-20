# settings-more (FIXER3) report

## Fixed
- Sidebar (bug 1): removed the local SettingsNavRow (diamond glyph, no icons, accent tick after label). settings_more.slint now imports SettingsNav from settings/nav.slint, with the same panel, title (y 35), search box (Icons.search, "Search settings" placeholder), section labels (y 169/398/577/711) and item rows (198/424/603/737 at 46 px pitch) as settings.slint. Search filter now applies to every nav row, not only Personalization.
- Caret / stray tick (bug 2): the stray accent tick in the active row was drawn by the removed SettingsNavRow. Not verified on screen (app not run); re-check shot 47 after rebuild.
- About (bug 3): "Background tasks / Run 5 s demo" row removed as the owner decided. Slint row moved up to y 482. NOTE mockup 49 still shows that row; the owner's decision overrides it.
- Launcher (bug 4): "Show on Discord" is disabled (dimmed, no touch) when Discord Rich Presence is off. The dropdown menu also hides then. common.slint: keyboard activation now respects disabled.
- Storage and Usage bars (bug 5): used-fill is at least 4 px when the share is > 0 (storage.slint, usage.slint).
- Updates (bug 6): status text starts at x 6px (the icon's x) when there is no status icon; x 70px when an icon shows.

## Notes
- Header: audit said "~6px higher", but the sidebar title was at y 42 against 35 on Appearance, so it was lower. Set to 35 to match.

## Checks
- `slint-compiler app.slint` exit 0. No warnings or errors; info-level only in my files.
- Nothing committed, no cargo, app not run.

## Deferred
- None.

## Memory
- Nothing used.
