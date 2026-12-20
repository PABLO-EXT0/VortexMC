# wall-skin report (FIXER3)

## Fixed
- Settings > Wallpapers, grid clipped with no scroll cue (bug 1): added a 40 px gradient fade over the bottom edge of the rotation grid (wallpapers.slint, shown only when there are more than 3 rotations). Card size (280x168) and pitch (302x232) already match the mockup, so they were left alone.
- Skin preview "Add an account" with an active offline account (bug 2a): the screenshot tour path in skin.rs had no account id, so the page treated Pablo as absent. The tour now marks the offline account active and shows "No skin set on this account" (profile state "none"). Real-app path unchanged: with no account it still says "Add an account".

## Not changed
- Bug 2a default figure: there is no Steve-like default skin asset in the page (skin/ has no assets; settings/assets has only wallpapers). The existing diamond placeholder is kept. Adding a figure needs an approved default skin PNG.
- Bug 2b card alignment: no change needed. Measured against the 1920x1080 canvas: preview is 864x390 at (87,142) and catalog 1334x444 at (87,554), the same as the mockup. The 720/1110 px sizes in the audit are the 1600x900 screenshot scaled by 0.833.
- Apply button is greyed in the tour because no preview is loaded; the mockup shows it orange. Shell/state detail, not changed.

## Deferred (shared files)
None.

## Checks
- slint-compiler ui/app.slint: exit 0; only info/default-value notes in my files, no errors.
- cargo +1.100.0 check -p vx-shell: finished, no errors.
- rustfmt on skin.rs: done (539 lines, under the 800 cap).
- Edited files: crates/vx-ui-slint/ui/pages/settings/wallpapers.slint, crates/vx-shell/src/pages/skin.rs. No commits.
