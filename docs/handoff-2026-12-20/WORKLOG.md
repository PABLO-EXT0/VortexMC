# UI rework work log, 2026-12-20 (branch claude/project-thread-o9fvma)

Base: claude/project-thread-is4tkb at 32463ce (all earlier UI fix PRs merged there). main is untouched by the rework.

## Commits on this branch
- 23cce55: owner feedback round 5 fixes (list below).
- f0e69ad: animation pass (page entrance, list stagger, overlay motion) + Appearance Reset button always visible.
- 9f1e77b: seven main pages rebuilt to the mockup directions the owner picked; first handoff docs.
- cb17ee9: polish after screenshots (Home hero full-bleed + shelf fits 1080p, sharp Instances hero cover, Accounts shows real skin figures), golden test fixtures for the new config key, crate size cap fix, round-3 mockups.
Local gate on cb17ee9: fmt, clippy -D warnings (all targets), all workspace tests, vx-shell no-UI tests, ledger check, lint-size, Windows check, `xtask package --native`: all pass. CI (GitHub Build) was NOT run on this branch.

## Round 5 owner feedback and what was done (23cce55)
Owner's screenshots: screenshots/owner-feedback/.
1. Pixel-art "Minecraft scenery" covers on instances were ugly -> generated covers replaced with the bundled wallpapers (crates/vx-ui-home/src/cover_art.rs, picked by FNV hash of instance id).
2. Appearance > Theme "Reset" looked out of place -> secondary Button, always shown (pages/settings/theme.slint).
3. Appearance sub-tabs (Theme/Wallpapers/Presets) not centred, highlight offset -> centred row, highlight from real tab x/width (pages/settings/appearance.slint).
4. Header logo went dark on theme change -> logo colorized with Tokens.accent (chrome/header.slint).
5. Buttons/dropdowns too bold -> 1px light outlines, lighter fills, accent edge on primary (controls/button-style.slint, buttons.slint, menus.slint).
6. Accent colour swatch not centred -> fixed (pages/settings/color-picker.slint).
7. "The game may not start" dialog was empty with no way forward -> lists problems, Open diagnostics / Instance settings / Play anyway (controls/launch_blocked_dialog.slint, app.slint).
8. Search bar "ugly glass" -> solid field with edge and focus ring (controls/inputs.slint SearchField).
9. Mods tab gave no hint which mods conflict -> warning badge + tooltip per mod and a banner linking to Diagnostics (crates/vx-ui-instance, vx-ui-pages/src/instance/content.rs, pages/instance/mod_tile.slint, content.slint).
10. Shaders listed in Mods tab too -> filtered (crates/vx-ui-instance/src/model.rs).
11. Runtime / Base build / Build profile dropdowns cramped; popup went behind a divider -> spacing fixed, bar moved last in tree (pages/instance/horizon_bar.slint).
12. Accounts "Remove profile" was plain text -> danger button.
13. Home wallpaper pill arrows did nothing -> prev/next work; picture icon picks a random wallpaper (crates/vx-home/src/appearance/cycle.rs, new bridge methods prev_wallpaper / random_wallpaper + ledger rows).
14. Header refresh button ran "check for updates" -> re-runs the current page's route hooks (Nav.refresh-page, crates/vx-ui-pages/src/lib.rs).
15. Account dropdown (top right) now shows each account's skin head (crates/vx-ui-panels).
Not verified on screen (fixture has no mods / no network): items 7, 9, 10, 11.

## Mockups (mockups/, open mockups/index.html; also live at the owner's private artifact gallery)
Brief used: mockup-brief.md. Round 1: home, discover, instances, accounts, horizon, skin, servers .html (A/B/C each). Round 2 redos: discover-v2, horizon-v2, skin-v2, servers-v2. Round 3: discover-v3 (D1 app store, D2 search-first, D3 magazine), skin-v3 (S1 catalog drawer, S2 wardrobe strip).
Owner picks: Home A, Instances A + filter chips, Accounts C, Horizon B2 (horizon-v2), Skin A2 (skin-v2) but wants an online Catalog, My servers C2 (servers-v2), Discover: rejected A/B/C/C2/C3; round 3 not yet reviewed.

## Page rebuilds (9f1e77b, cb17ee9). Screenshots of the result: screenshots/current/
- Home: ui/pages/home/{hero,hero_slide,shelf_card,recent_rail}.slint; new config key appearance.home_greeting (Settings > Home & startup toggle).
- Instances: ui/pages/instances/{hero,chips,card,toolbar}.slint; filters in crates/vx-ui-instances/src/filter.rs.
- Accounts: ui/pages/accounts/{carousel,info_bar,account_row}.slint; crates/vx-ui-accounts.
- Horizon: ui/pages/horizon/{header,pipeline,log_next}.slint; crates/vx-ui-horizon/src/page.rs.
- Skin: ui/pages/skin/{preview,rail,segment,browser}.slint; crates/vx-ui-pages/src/skin*.
- My servers: ui/pages/servers/board-*.slint; crates/vx-ui-servers-page/src/page/saved.rs.
- Discover (C3, rejected): ui/pages/discover/{hero_band,bento,filter_chip,install_slot,tile_icon}.slint.
Known gaps: OPEN.md.

## Owner's verdict
On 2026-12-20 the owner called the reworked UI "absolute garbage" and is moving the UI rework to another agent. Treat everything above as reference, not as approved design.
