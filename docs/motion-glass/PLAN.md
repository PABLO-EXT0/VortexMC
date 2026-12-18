# VortexMC motion, glass and bug-fix plan

Approved by the owner on 2026-12-18 with the defaults below. Work goes stage by stage; after each stage the work is pushed and the owner checks in before the next one. Progress: `PROGRESS.md` in this folder.

## Goal

Every click, hover, page and list in the launcher visibly reacts, with frosted glass everywhere, and the 11 reported bugs are fixed.

## Bugs and their causes (main @ 545f4b9)

| # | Bug | Cause |
|---|---|---|
| 1 | Top-right head shows the wrong skin after switching profile | `Chrome.avatar` is only refreshed when the Accounts page reloads (`vx-ui-accounts/src/page.rs`). Account menu switches and Skin page apply/upload/reset never refresh it. |
| 2 | Discover needs Load more | Infinite scroll only fires on scroll. When results fit on screen (`content-height: max(540px, …)` in `discover/results_panel.slint`) it never scrolls, so the next page never loads. No button fallback. |
| 3 | Instances cards show only a letter | Instances only uses a custom cover; Home falls back to the newest screenshot, Instances does not. |
| 4 | Instance pages too big | Fixed 1392×868 canvas, 20 px titles, 112 px rows; never shrinks. |
| 5 | Shader / resource pack / some mod icons missing | Packs and shaders never get an `icon_path` (only `list_mods` sets one). Some mods pick the wrong file (`fabric.mod.json` icon size map, `neoforge.mods.toml`, `logoFile`). |
| 6 | Mod rows too big | Each item is a full-width 1312×112 row. |
| 7 | "AccountsHorizon" header labels overlap | Tabs sit at fixed `SLOTS` x positions (`vx-ui-settings/src/header_tabs.rs`) measured for the default order; reordered tabs land in slots that are too narrow. |
| 8 | Horizon can't scroll to the bottom | Page fixed at 1035 px tall and placed 161 px down, so the scroll area runs past the window. |
| 9 | Skins/Capes dropdown behind the skin cards | The menu is declared before the card grid in `skin/browser.slint`. |
| 10 | My servers looks bad | One huge empty panel with a tiny icon and button. |
| 11 | Settings reloads the whole page between groups | Personalization sections are in `SettingsPage`, the rest in a separate `SettingsMoreHost`; crossing groups swaps the whole page. |

## Part 1: motion system

New tokens in `ControlStyle` (all zeroed by reduced-motion):

| Token | Value | Use |
|---|---|---|
| `press` | 90 ms | press-in |
| `release` | 240 ms | release with overshoot |
| `fast` / `normal` / `page` / `slow` | 120 / 160 / 220 / 280 ms | existing (page, slow slightly longer) |
| `stagger` | 35 ms per item, max 10 | list entrances |
| `ease` | ease-out-quart | all moves |
| `spring` | cubic-bezier(0.34, 1.56, 0.64, 1) | release, pop-ins, pills |
| `press-scale` | 0.96 buttons, 0.98 cards | press feedback |

Motion level setting in Settings > Motion & sound: Lively (default), Subtle (half distances, no overshoot), Off (reduced motion).

Shared pieces in `ui/widgets/motion.slint`: Pressable (scale + darken, spring release, keyboard too), Ripple (grows from the click point while held, fades on release, clipped), HoverLift, FocusRing (grows in), Reveal/Stagger, SectionSwap (directional slide + fade of only the inner content), Pop (menus scale 0.94→1 from the anchor), Skeleton shimmer, CountUp.

Where they go: every control (buttons, toggles, sliders, checkboxes, dropdowns, rows); header (tab dip, spring underline, account chip ripple, head crossfade); directional page slides; Home shared-element expand when picking an instance; Instances card wave, hover cover zoom, view morph; Instance page tab swap, tile stagger, collapse on remove; instance settings group reveals and save flash; Settings section-only swap with spring sidebar highlight; Discover result waves and install morph; Skin crossfades and pop dropdown; Accounts/Horizon/Servers/Downloads/Notifications staggers, count-ups, eased progress.

Budget: nothing longer than 320 ms, entrances never block input, staggers cap at 10 items. Slint software renderer: animate transforms/opacity on moving panels only.

## Part 2: glass

- Lighter, wallpaper-tinted frost: base tint ~42% (strong ~58%), 15% of the wallpaper palette colour blended in; Glass slider still scales it.
- Gradient edge (bright top-left to faint bottom-right) plus a 1 px top inner highlight.
- Faint frost grain (2–3% alpha).
- Glass on controls: secondary buttons, inputs, dropdowns, menus, tooltips, tab pills, header.
- Hover brightens frost and edge.
- Text-heavy panels keep the stronger tint; check on the darkest and brightest wallpapers.

## Part 3: fixes

1. Shared "active account or skin changed" event fired by the account menu, Accounts and Skin pages; header reloads the head (cache skipped after a skin change), crossfading.
2. "Load more" button at the end of Discover results (spinner while fetching), auto-load still on scroll, works with no instance chosen; "Showing N of M".
3. Instance cards use the Home cover rule: custom, else newest screenshot ≥ 480 px, else palette gradient with the instance icon.
4. Instance pages fit the window: titles 20→16 px, rows 112→64 px, ~25% tighter padding, max content width, compact two-column field cards.
5. Backend returns `icon_path` for packs and shaders (pack.png cached once); mod icon lookup handles Fabric size maps, Quilt, NeoForge/Forge `mods.toml`, `logoFile`, picks the largest square image.
6. Mods/packs/shaders as tiles: 3 per row at 1920 (2 when narrow), ~72 px tall, icon, name, version, switch, "…" menu; search and count above.
7. Header tabs flow from their real text widths with an even gap; default order keeps today's look.
8. Horizon page height follows the window; scroll-edge fades.
9. Skin category menu drawn above the cards, glass style, closes on outside click, pops.
10. My servers redesign: welcome card with quick-start tiles (Vanilla, Fabric, Paper, Import), glass server cards (pulsing status, version, players, RAM, LAN address copy, Start/Stop with ring), detail page with Console/Players/Add-ons/Settings tabs; tour fixtures for empty, two servers, running, detail.
11. One Settings page and one sidebar for all 12 sections; only the right-hand content swaps.

## Part 4: stages and workers

- **Stage 1 (Wave 0, foundation):** project rules in repo; spike that `transform-scale` renders in the software renderer (fallback: inset press); motion tokens, Motion level setting, `widgets/motion.slint`; Glass v2. Owner check-in.
- **Stage 2 (Wave 1, 13 parallel workers, separate files):**

| Worker | Owns | Delivers |
|---|---|---|
| A Controls | `controls/*.slint` | All shared controls on the new blocks |
| B Header layout | `chrome/header.slint`, `host/nav.slint`, `header_tabs.rs` | Bug 7, header motion, directional page slide |
| C Header head | `vx-ui-accounts`, `vx-ui-skin` Rust | Bug 1 |
| D Home | `pages/home/*`, `vx-ui-home` | Shared-element expand, rail/hero motion |
| E Instances list | `pages/instances/*`, `vx-ui-instances` | Bug 3, card motion |
| F Instance page | `pages/instance*.slint`, `pages/instance/*`, `host/instance.slint` | Bugs 4, 6, tab swap |
| G Icons backend | `vx-content` packs/mods icons, bridge | Bug 5 |
| H Instance settings | `pages/instance_more/*` | Bug 4 for settings/saves/diagnostics |
| I Settings | `pages/settings*`, settings routing in `app.slint` | Bug 11 |
| J Discover | `pages/discover/*`, `vx-ui-discover` | Bug 2 |
| K Horizon + Skin | `pages/horizon*`, `pages/skin/*` | Bugs 8, 9 |
| L My servers | `pages/servers/*`, `vx-ui-servers*` | Bug 10 |
| M Accounts + panels | `pages/accounts.slint`, `pages/panels/*` | Motion and glass |

- **Stage 3 (Wave 2):** integrate, `scripts/ci-gate.sh` + Windows check in one cached Build round, Linux + Windows screenshots and motion strips, review, fix-ups, PR to `main`.

## Part 5: verification

Stills (Linux + Windows) prove layout and glass. Motion strips: the tour triggers an interaction and grabs frames at 0, 60, 120, 200, 320 ms, saved as a strip and a short clip, judged in the gallery.

| Item | Proof |
|---|---|
| Press + ripple | Strip: primary button, icon button, toggle, card |
| Page slide | Strip: Home→Instances and back |
| Settings swap | Strip: Appearance→Launcher, sidebar pixels unchanged |
| Home expand | Strip: picking an instance |
| Glass | Every page on darkest and brightest wallpaper, panel-edge crop |
| 1 | Header crop before/after account switch and skin apply |
| 2 | Discover end of results with button, after one click, with no instance |
| 3 | Cards with screenshot, custom and no cover |
| 4 | Northstar overview/settings at 1920×1080 and 1280×720 |
| 5 | Mods/packs/shaders tabs, every tile shows its icon |
| 6 | 30 mods, 3 per row, ≥ 18 visible |
| 7 | Header: Accounts before Horizon, default order, two hidden |
| 8 | Horizon scrolled to bottom at 1080 and 720 high |
| 9 | Skin menu open over cards |
| 10 | Servers empty, two, running, detail |
| 11 | Settings strip + all 12 sections |
| Reduced motion | Full still tour with Motion Off |
| Speed | Frame time < 16 ms during page switches and Home expand on the CI runner |

## Defaults chosen by the owner

1. Motion level setting, Lively on.
2. Mods grid 3 per row (2 narrow).
3. Instance pages ~25% tighter.
4. Lighter wallpaper-tinted glass with grain.
