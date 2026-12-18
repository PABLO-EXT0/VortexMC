# Requests from the skin page

- Choose PNG and the custom Apply (`SkinState.choose-png` / `apply-current`, in crates/vx-shell/src/pages/skin.rs) are no-ops. A native file picker needs a dialog crate. `rfd` is not in Cargo.lock, so this needs a decision to add it (Cargo.toml and Cargo.lock are outside my files).
- Cape favourites: the mockup shows a heart on capes, but there is no backend method to save a cape. Shown and disabled for now. Needs a save-cape method in vx-game if wanted.
- Header (chrome, not mine): mockup 20 shows "Sign in" and 21/22 show "Pablo" with a head. The header account block is not wired to the active account in the tour.
- Figure renderer (crates/vx-ui-skin/src/renderer_figure.inc.rs, my crate but a large change): the figure draws smaller than the mockup, in a different pose. Left for a follow-up.
