# Requests for other owners (from the Discover page audit)

- Nav bar (app.slint / chrome): the top-left mark in the render is the spiral vortex. The mockup shows a "V" mark. The owner said keep the vortex, so the mockup is the outlier: confirm which one ships.
- Nav bar (chrome): the account chip reads "Sign in" in the render; the mockup shows "Pablo". This depends on the account state in the tour fixture, not the Discover page.
- Wallpaper (shell / settings): the render's background differs from the mockup's (windmill village vs cherry dusk). Panel transparency cannot match the mockup exactly until the wallpaper matches.
- tokens.slint / controls: DiscoverButton labels use weight 600 (shared control). The mockup reads about 500 on Install and Search. Decide the control weight in tokens, then Discover follows.

## Status (w2, shared-file pass)
- Nav mark: owner keeps the vortex icon (app-icon.png). Restored in chrome/header.slint; no change requested.
- Account chip: tour shows "Pablo" with a skin head (`pages/tour.rs`, `vx-ui-shell` keeps it signed in before each snapshot).
- Wallpaper: the tour now uses per-state wallpapers. Discover states keep the default windmill; the Discover mockups' scene was not checked, so this is left.
- Control weight (DiscoverButton, 600): left as a decision. Measured on Settings 37 and Instances 26 buttons, the mockup label ink is 20-25% heavier than the render at 600 and its text is 7-14% wider, so the mockups do not support lowering to 500. Kept at 600 in controls/buttons.slint.
