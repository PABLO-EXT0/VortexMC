# Shared requests (append-only, from area fixers)

## From fix-b (instances, accounts, horizon)
- scripts/seed-fixture-home.sh: the live instance covers are the seeded screenshots, which are flat gradient PNGs (`png()` with a solid rgb). That is why five live cards read as bare colour blocks. Please make the seeded screenshots show a textured scene (or leave them out for some instances) so the live check shows real cover art. The card now falls back to the shared ItemIcon when there is no cover, but it cannot tell a flat fixture cover from real art.

## From settings-shared (fix2, batch d)
- crates/vx-ui-shell/src/lib.rs (tour, around line 598): state 38-settings-wallpapers loses the bell unread dot. `set_has_unread(true)` runs once per shot, so something on the 38 path (likely the wallpaper decode or `set_tour_theme`, which runs for 02/03 and the state after them) clears it again. Please set it after the wallpaper swap too, or re-set it when the decode finishes. Owner: vx-ui-shell.
