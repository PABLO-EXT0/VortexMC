# Audit 01 (round 2): Home page + header / caption bar

Scope: r3-1180 01-home and 02-home-dropdown-open, r3-empty-1180 01-home, r3-2560 01-home (sharpness), r3-1920 01-home and 02 (cross-check), header crops at 1180/1920/2560. Mockups: Linux/01-Home-Bookshelf.png, Windows/01-Home-Bookshelf.png. Read-only; repo not changed.
Line numbers below refer to the current files (r1 line numbers were stale; several r1 lines moved).

## r1 status (home + header)
- FIXED: duplicate "Hello" shadow text (hero.slint now has one Text); recent-rail heading 26/600; pager uses SVG chevrons/image icons; "+ Create instance" rename in dropdown; picker has a selected row; empty-state card now 540 px wide with disabled pager; wordmark is bold and wider; icon pitch 1321/1381/1441/1501 (60 px) matches mockup; avatar chip is visible (#3A414D); bell dot 9 px; Linux caption circles present at 1920/2560; header tint is darker.
- PARTIAL: selected-card title (now elides, but the box is still 196 px; see H1); cover fallback (Fabric card is still a flat navy block at 1180/1920); skin figure (shows at 1920, missing at 1180; see H2).
- NOT FIXED: accent still peach (tokens.slint:4); status dot still green while text says "Offline" (see H3); header chevron still faint.

## Home
- [P1] Selected card title is still truncated to "Create ..." at 1180 and 1920, so the name is unreadable. The title is elided, but its box is only 196 px inside a 540 px card, and the chevron sits after the cut. Mockup shows the full name on one line. — `pages/home/instance_card.slint:64-66` — fix: on the title Text set `width: 400px;` and move the chevron Image at :66 to `x: 412px; y: 25px;` (keep 16×10). Verify with a 20-character name.
- [P1] Skin figure is inconsistent. At 1920 and 2560 the figure renders at about x 115-278, y 175-470, matching the mockup. At 1180 and in the empty state the figure is gone and the greeting shifts left to x≈106 (text-x 86 path). Same account, same data, so the `has-figure` gate (`root.player.width > 0`) is racing the texture load or is sized by the window. — `pages/home/hero.slint:12-13, 16-21`; wiring in `host/home.slint:145` (HomeState.player) — fix: make `player` load before first paint (blocking decode at startup, or keep the last texture) and never gate the text on it; make the figure always present for a signed-in account, with a bundled default Steve/Alex texture as fallback so it never disappears between sizes.
- [P1] Status dot is green while the label says "Offline". Pixel check on r3-1920 gives (153,223,177) = #99DFB1 at the dot. The code at `hero.slint:30` already has the conditional, so either the shots were built before that change or `account-type` is non-empty while the text shows "Offline". Confirm in a fresh build. — `pages/home/hero.slint:30` — fix: derive both dot and label from one property: `property<bool> online: root.account-type != "";` then `background: online ? #99DFB1FF : #7A8190FF;` and `text: online ? root.account-type : "Offline";`.
- [P2] Greeting left edge does not line up with the rail. "Hello, Pablo" starts at x≈173 at 1920 (x≈106 at 1180) while "Recently played" and the first card start at x 86 (1920) and x 53 (1180). The mockup has the greeting at x 330 with the figure at 115-278. — `pages/home/hero.slint:13` (`text-x: 244px` with figure, 86px without) and `hero.slint:23` — fix: with figure, set `text-x: 330px` (canvas units); without figure, set `text-x: 86px` so it matches the rail's left edge.
- [P2] "Offline" label (16 px, #FFFFFFE8) sits on bright sky with no scrim and is almost unreadable at 1180 (≈8 px cap height on a light background). — `pages/home/hero.slint:32-35` — fix: `font-size: 18px; color: #FFFFFFFF;` and add a soft shadow or a `#0E1117A0` pill behind the status row (x `text-x`, y 198, width 120, height 30, radius 15).
- [P2] Accent is still #FFBC79 (peach). Launch button, active tab, underline and SELECTED label are peach; the mockup gold is #FFD277. — `tokens.slint:4` — fix: `in-out property<color> accent: #FFD277FF;`. Check the theme presets, since Tokens is app-wide.
- [P2] The "New instance" tile at 1180 is nearly invisible (fill #FFFFFF06, border HomeStyle.light-border), so it reads as floating text on the wallpaper. At 1920 it reads only slightly better. — `pages/home/recent_rail.slint:136-148` — fix: `background: new-area.has-hover || new-keys.has-focus ? #FFFFFF1A : #FFFFFF0D;` and `border-color: #FFFFFF2E;`. Keep the + at 28 px.
- [P2] Cards without a cover are flat blocks (Fabric 1.21.1 is a plain navy rectangle at 1180 and 1920). The mockup gives every card an image. Fallback gradient is not applied. — `pages/home/instance_card.slint` (cover/fallback selection; the `fallback` binding comes from `recent_rail.slint:128`) — fix: when `!has-cover`, fill with `@linear-gradient(180deg, #2A3A52FF 0%, #141A24FF 100%)` and drop the wallpaper crop.
- [P2] Instance picker has about 60 px of dead space under "+ Create instance" at 1180 and 1920 (panel ends at y≈760 canvas, last row ends ≈y 690). — `pages/home/instance_picker.slint` (panel height; not located by line in this pass) — fix: size the panel to `rows × 47px + 16px` (4 rows + action row ≈ 260 px) instead of the fixed height.
- [P2] Dropdown panel overlaps the "Recently played" heading at 1180 (the heading shows through under "Create Workshop"). Acceptable for a popover, but the heading should be dimmed or the panel should have a stronger backdrop. — `pages/home/instance_picker.slint` background fill — fix: panel fill `#15181EF2` (currently translucent), and add a 1 px `#FFFFFF1A` border.
- [P3] Launch button label uses the ▶ text glyph in a fallback font; the play icon is an SVG drawn at 18 px above the label at 1920 (misaligned by ~4 px vertically vs the text). — `pages/home/instance_card.slint:96-101` — fix: put the icon and label in one Row with `spacing: 8px` and centre both vertically.
- [P3] Picker ✓ is a text glyph at 1920; it looks thin next to the 19 px label. — `pages/home/instance_picker.slint` (check mark) — fix: use `icons/check.svg` at 18×18, colorize `Tokens.accent`.
- [P3] Pager at 1180 is 124×50 at the top right of the rail, and its top edge sits 9 px above the rail's heading baseline. Nudge to align its centre with the "Recently played" heading. — `pages/home/recent_rail.slint:68` (`y: 374px`) — fix: `y: 383px` (heading at 393 with 26 px text centred on ~405).

## Header / title bar + caption buttons
- [P2] Header wordmark and icons are now aligned at 1920 and 2560 (V tile, "VortexMC", tabs, icon group). Tab label gaps are 51/51/56/50/50 px; the Instances→Skin gap is 5 px wider than the rest because the Skin x is fixed to the mockup. Leave as-is unless the mockup says otherwise. — `chrome/header.slint:103-108` — no change required (noted).
- [P2] Account chevron at 1920 is still faint and small (12×7 px, #ink, next to the 19 px "Pablo" label). — `chrome/header.slint:210-214` — fix: `width: 12px; height: 8px; colorize: Tokens.ink;` and `x: parent.width - 11px`.
- [P3] Header hairline at the bottom is still lighter than the mockup. — `chrome/header.slint:74` — fix: `background: #FFFFFF0E;` (already set, verify the build includes it).
- [P3] Linux caption buttons: circles are visible at 1920 and 2560 and the glyph centres match. At 2560 the close/maximise circles look slightly lighter than the 1920 render; confirm fill is #333636 at both sizes. — `frame/caption-linux.slint` — no change required unless the fill differs.
- [P3] Background wallpaper: at 1920 and 2560 the sky and windmill read sharp. At 1180 the wallpaper is still soft at the top-left (the canvas upscale is not fully removed). I did not zoom-test the 1180 pixel grid. — `crates/vx-ui-slint/src/shell.rs:34-51`, `crates/vx-ui-skin/src/wallpaper.rs:55-60` — fix: confirm the decode target is the canvas size (1920×1080 × dpi, capped at 2560×1440) and not the window size.

## Not in scope, noted once
- Instance pages show "Loading instance…" (`pages/instance.slint:144`); instance controller not wired, owned by another thread.
- Discover/Skin "could not reach" states are expected with network blocked.

## Files to change
- `crates/vx-ui-slint/ui/pages/home/instance_card.slint` (title width :64-66; cover fallback; launch icon row :96-101)
- `crates/vx-ui-slint/ui/pages/home/hero.slint` (text-x :13, figure gate :12-21, status dot/label :28-35)
- `crates/vx-ui-slint/ui/pages/home/recent_rail.slint` (new-instance tile :136-148; pager y :68)
- `crates/vx-ui-slint/ui/pages/home/instance_picker.slint` (panel height, fill, check icon)
- `crates/vx-ui-slint/ui/chrome/header.slint` (chevron :210-214)
- `crates/vx-ui-slint/ui/tokens.slint` (accent :4, app-wide)
- `crates/vx-ui-slint/src/shell.rs` and `crates/vx-ui-skin/src/wallpaper.rs` (skin/wallpaper load timing; decode target)
- `host/home.slint:145` (HomeState.player wiring; data, not styling)

Counts: P1 3, P2 8, P3 5 (16 findings). r1 P1/P2 still open: accent (P2), status dot (P2 in r1, P1 here), selected-card title (partial), skin figure (partial), cover fallback (partial).
