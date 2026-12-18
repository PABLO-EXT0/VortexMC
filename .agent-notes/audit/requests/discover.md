# Requests for other owners (from the Discover page audit)

- Nav bar (app.slint / chrome): the top-left mark in the render is the spiral vortex. The mockup shows a "V" mark. The owner said keep the vortex, so the mockup is the outlier: confirm which one ships.
- Nav bar (chrome): the account chip reads "Sign in" in the render; the mockup shows "Pablo". This depends on the account state in the tour fixture, not the Discover page.
- Wallpaper (shell / settings): the render's background differs from the mockup's (windmill village vs cherry dusk). Panel transparency cannot match the mockup exactly until the wallpaper matches.
- tokens.slint / controls: DiscoverButton labels use weight 600 (shared control). The mockup reads about 500 on Install and Search. Decide the control weight in tokens, then Discover follows.
