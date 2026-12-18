# VortexMC new UI: screenshot audit report

Branch `claude/brave-chatelet-eec0fe`, 2026-12-18. Nothing was released, tagged or merged to main.

## How the audit ran

1. **Coverage.** The screenshot tour (`scripts/local-shots.sh <dir> all`) has a state for 53 of the 54 Linux mockups, named after the mockup (for example `Settings@37-settings-appearance` → `37-settings-appearance.png`). The missing one is 08 (close-button hover), which a tour can't reach. Its colour was checked in code instead: Linux #D34446, Windows #C42B1C. `scripts/local-shots.sh <dir> live` also renders 12 live pages against a seeded fake data home (`scripts/seed-fixture-home.sh`). The tour window is exactly 1920x1080, the same as the mockups. Mockup → state table: `.agent-notes/audit/states.md`.
2. **Per-page pass.** 11 Haiku agents each took one page family and fixed about 190 of 210 findings. Their notes are in `findings/` and `requests/`.
3. **Opus review, round 1.** 4 Opus reviewers compared all 65 renders with the mockups and logged 299 findings (40 P1, 135 P2, 124 P3) in `review1/findings-{a,b,c,d}.md`. 7 Haiku fix rounds followed.
4. **Opus review, round 2.** Done on fresh renders, it found 9 P1, 63 P2 and 200 P3 in `review2/findings-*.md`. Most of the P3s are smaller nits that round 2 was asked to look for. Every P2 was fixed except the ones listed below. The skin figure P1 failed twice with Haiku, so it was escalated to Sonnet and fixed (3815ef3).
5. **Final renders.** They are in `final/` (tour) and `final/live/`. The first-round "before" renders are in `review1/`. Both are JPEG q85. Each page's before and after paths are in `report-data.md` §1.

## Pages covered

- Home: 01–04 and 07
- Downloads and Notifications panels: 05, 06
- Discover and its six menus: 09–16
- Instances: 17–19
- Skin: 20–22
- Accounts: 23, 24
- Horizon: 25
- Instance: Overview, Content (mods, resource packs, shaders), Build profile, Saves (worlds, screenshots, servers, backups), Diagnostics, Ignored warnings, Settings and Mod information (26–36, 50, 54)
- Settings, all 16 sections: 37–49, 51–53
- Live: Home, Instances, an instance's five tabs, Discover, Skin, Accounts, Horizon, Settings

## What was fixed (highlights)

- **Shell.** Fixed:
  - The header was drawn in the middle of the window, over the pages.
  - The caption buttons showed text tooltips.
  - Tab labels were clipped.
  - The accent was forced to red by the wallpaper picker.
  - Route-change handlers overwrote each other; there is now one dispatcher.
  - The window now scales to a 1920x1080 design canvas.
  - The wallpaper was pixelated. It is now decoded with Lanczos3 at the window's physical size.
  - Popovers were see-through.
  - The bell now has its unread dot, and maximize switches to the restore glyph.
- **Pages.**
  - Every page was moved to within about 1–2 px of its mockup: geometry, type sizes and weights, and copy.
  - Both Settings modules now share one panel, row, toggle, dropdown and heading style.
  - Instance tabs are sized to their text.
  - Live values are formatted (Loader, Base build, window size, "1 day ago").
  - Empty, loading and error states are designed. Discover shows "Couldn't reach <source>" with Retry.
- **Live data.**
  - The instance Overview, Content, Saves, Diagnostics and Settings tabs and the Launcher-to-Usage Settings sections were placeholders. They are now wired to the back end.
  - The Home picker lists real instances.
  - Accounts show real skin heads.
  - The live backdrop uses the configured wallpaper.
- **Skin.**
  - The 3D figure is fixed. The fixture skins were flat grey and the head turn was too wide.
  - A native file picker (Choose PNG, checked as a 64x64 or 64x32 skin) is added.
  - Cape Apply had uploaded the cape as a skin; that is fixed.
  - Cape favourites are now saved by the back end.

## Left (and why)

- **Item art.**
  - Mods, packs, shaders, results and downloads use the shared `ItemIcon` letter tile, because the back end supplies no project icons offline.
  - Fixture skins have no hat brim or jacket layer detail.
- **Network.** In this container Modrinth, CurseForge and Mojang are blocked, so live network pages show their offline or error states. They were not checked against real data.
- **Windows.** The Windows caption was checked against mockups in code only, since this container can't render Windows. The Windows Build job is green.
- **Owner calls** (see `docs/ui-handoff/handoff/decisions.md`):
  - The header logo: the app's vortex icon or the gold V tile.
  - The accent: #FFBC79 or the mockups' #FFD277.
  - The hero status: account type or "Online".
- **About 70 P3 nits from round 2** are listed with reasons in `report-data.md` §3. Examples: notification row titles about 1 px wide, a thin "+" glyph, check-mark stroke weight, and panel tint warm versus cool. None of them is a layout break.
- **Untested.** The rfd file picker on a real desktop. Servers "Add server" and the screenshot "View" button are not wired yet.
