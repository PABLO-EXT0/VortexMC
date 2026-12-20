# tour: screenshot tour fixes (crates/vx-ui-shell/src/lib.rs)

Fixed
- Bug 1 (05/06 show the instance dropdown from 04): the tour timer now clears HomeState.picker-open and Nav.active-panel before every state. Panel shots (05, 06) do not call Home's reload, so the picker stayed open. The reset runs after the previous shot is saved and before the new state is set.
- Bug 2 (02 and 03 themes): new `set_tour_theme`. 02-home-cherry-dusk applies the bundled cherry-dusk.webp, 03-home-aurora applies aurora.webp. Each gets its sharp and blurred wallpaper, the accent that vx_ui_skin::wallpaper::accent decodes from it (also written to SettingsState wallpaper accent), and Tokens.accent. Both wallpapers exist in crates/vx-home/assets/wallpapers. The state after a theme (04) restores the bundled windmill wallpaper and the accent captured before the first theme.

Not changed
- No Deferred changes. No vx-shell files touched.

Checks
- rustfmt --edition 2021 on lib.rs: done.
- cargo +1.100.0 check -p vx-ui-shell: Finished, no errors or warnings shown.
- Not run: the app or the tour itself, so the screenshots are unverified.

Note: lib.rs is 633 lines (cap 800).
