# Requests from the Home page audit (files I do not own)

- shell.rs (tour setup): tour states 02-home-cherry-dusk and 03-home-aurora must set the wallpaper to cherry-dusk and aurora. The tour currently shows windmill-dusk for every Home state, so the mockup backgrounds and accent are wrong for 02 and 03.
- Accent (appearance / tokens): for the windmill wallpaper the mockup accent is #FFD277. Tour renders show #FFBC79 for Launch, the tab underline and the picker's selected row. Check the accent calculation in vx-home/appearance or the wallpaper accent path.
- Tour fixture for the hero figure: a skin texture is needed in the tour fixture so the hero shows the mockup's figure. This needs an asset from the owner.

## Status (w2, shared-file pass)
- Tour wallpapers: 02 uses cherry-dusk and 03 uses aurora (`vx-ui-shell/src/lib.rs`, `tour_wallpaper`). Decoded before the snapshot.
- Accent: owner decision (amber #FFBC79 stays). Left as decided.
- Hero figure: the tour renders the figure from the bundled skin (`pages/tour.rs::hero_figure`). Live path unchanged.
- Hero status "Microsoft" vs mockup "Online": still the owner decision noted in home.md findings. Left.
