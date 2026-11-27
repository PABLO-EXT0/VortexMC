# UI score sheet (Stage B, phase 1) — 2026-11-27

Source: reading the code (`graphify query`/`explain`, then the named lines) and the live preview at 1100x760.
**No frame time, CPU or RAM number was measured**: no build, no real window. Impact (5 = worst) is a judgement.
Owner's overall score: 4/10. Line numbers are as of `ad71b57`.

## Lag and stutter

| # | Impact | Finding | Evidence | Status | Fix (phase) | Timing |
|---|---|---------|----------|--------|-------------|--------|
| L1 | 5 | Lists are replaced, never updated: every card and row is destroyed and rebuilt on each window change while scrolling (every 40 px step that moves the range) and again when pictures arrive. Hover state is lost; pictures are copied again. | `u6view.rs:487` `set_cards/set_rows(model(..))`, `u6host.rs:54` `SCROLL_STEP`, `load_picture` ends in `render`; 133 `set_*(model..)` calls, 0 `set_row_data` | confirmed in code | keep one `VecModel` per list, update changed rows (3) | unmeasured |
| L2 | 4 | The skin figure is rasterised on the UI thread from a 16 ms timer. The plan said "own thread": it is not. A code comment there calls it a 20 ms frame; rendering pauses 150 ms after a scroll. | `ui_u4.rs:1123`, `paint_figure` | confirmed in code | render on a worker, post the image (3) | unmeasured (comment only) |
| L3 | 4 | While a game runs, the Instances list or instance page is re-rendered every second, rebuilding its models. | `pages_u5/instances.rs:80`, `pages_u5/instance.rs:165` | confirmed in code | update only the clock text (3) | unmeasured |
| L4 | 3 | Software renderer: large translucent areas (glass panels, backdrop, scrims, page fades) cost per pixel, and grow with window size. Partial redraw exists (buffer age in Slint's winit backend). | `shell.rs:579` | renderer confirmed; cost not | measure first; opt-in GPU is the owner's call | unmeasured |
| L5 | 2 | Instances grid builds every card; no windowing found. | `instances.slint:1108-1123` | confirmed in code | window it like Discover (3) | unmeasured |
| L6 | 1 | Wallpaper and the Home flat figure are decoded on the UI thread (on change only). | `shell_layout.rs:214`, `ui_u4.rs:2264` | confirmed in code | worker thread (3) | unmeasured |

Not causes (checked): Slint 1.18's `Flickable` already animates mouse-wheel scrolling, so "smooth wheel scroll" needs L1
fixed rather than new code; Discover pictures already decode off the UI thread; Discover cards and rows are already windowed.

## No animation (state at `ad71b57`, then after this branch)

| # | Impact | Finding | After this branch |
|---|---|---------|-------------------|
| M1 | 5 | No page, dialog, popup, dropdown, toast or palette transition anywhere (26 `animate` lines for 197 `TouchArea`s). | Done for the shared dialogs, `AnchoredPopup`, toasts, palette, launch menu and the default layout's pages. |
| M2 | 4 | Weak hover/press: 95 `has-hover` uses, mostly snapping; press shown almost only on `Btn`. | Buttons, toggles, chips, tabs, instance cards, Discover cards and shared hover colours ease or show press. |
| M3 | 2 | Busy button showed a static `◌`. | Pulsing-dot spinner. |
| M4 | 2 | `Theme.dur-*` ignores Lite motion (0.5) although `LayoutTheme` honours it; the OS reduced-motion setting is passed as `false`. | Open: `shell.rs` `paint` should use `motion::motion_scale`; `shell_layout.rs:370`. |
| M5 | 2 | Still without motion: exit transitions (Slint drops the element at once), Discover-to-Horizon switch (same `U6Host`), tab content, Crit/Leather/XMCL/Prism own pages and dialogs; `Skeleton` pulses even under reduced motion. | Open. |

## Ugly / inconsistent

| # | Impact | Finding | Evidence | Status |
|---|---|---------|----------|--------|
| V1 | 4 | `Elev` (the fake shadow) is drawn *over* its surface: dialogs, popups and pickers come out near black (`#070E12` instead of `#0F1920`). Flat, muddy overlays. | `kit.slint` `Elev` is a child of the surface; pixel read from preview shots | confirmed in preview; fix in phase 4 (changes all layouts, check against references) |
| V2 | 4 | Surfaces barely separate: surface/bg contrast 1.07, surface-2/surface-1 1.10; everything leans on 1 px borders. | token values | computed |
| V3 | 3 | Instance cards truncate names to five letters ("Survi...") at 1100 px while the card has room. | `shots/ui-polish/before.jpg` | seen in preview, not confirmed in the app |
| V4 | 3 | Horizon: the second line of rows is cut off ("Installed builds", "Servers"). Matches the owner's open "pictures messed up" item. | `before.jpg`; row heights `pages/snap.rs` `height_at` | seen in preview, not confirmed in the app |
| V5 | 3 | No type or spacing scale in use: 178 literal font sizes (21 values), 22 radius values, 31 spacing values, 113 literal colours in `ui/*.slint`. | grep | confirmed |
| V6 | 3 | Data-dump pages (Horizon), large empty hero area on Home. | `before.jpg` | Home art is Rust-drawn and blank in preview: judge in the real app |
| V7 | 1 | Command palette stretches to the window's height. | `motion-toast-palette.jpg` | seen in preview, not confirmed in the app |

Not scored: Skins (no preview scene).

## To measure when the owner is back (real window)
Frame times per page, Discover scroll, dialog open and page switch with the new fades at the owner's window size and
4K-scaled; idle CPU (must stay ~0%); idle RAM (62-75 MB baseline).

## Order of work (proposed)
L1, L3, L2 (phase 3) → V1, V3, V4 → style direction and V2/V5 (phase 4) → M4, M5.

## State after `claude/ui-fixes-1-3-305e37` (see `Decisions.md`; frame times and RAM still unmeasured)
| # | State |
|---|-------|
| L1 | Done: Discover, U6 rows and bars, Instances, Prism tiles, instance mods, screenshots, console and tab strip update in place. Dialogs, settings sheets, worlds, servers and health still replace their lists. |
| L2 | Done: animation frames are drawn on a worker thread; forced frames (first, resize, still) are not. |
| L3 | Done: header only (Console tab, Prism and XMCL still redraw the page, now in place). |
| L4 | Open (owner's renderer decision). |
| L5 | Done: only rows within 200 px of the view have cards. |
| L6 | Open: wallpaper and flat figure still decode on the UI thread, once per change. |
| M4 | Done for Lite motion and the skeleton pulse. The OS reduced-motion setting is still not read. |
| V1 | Fixed. |
| V3 | Fixed: Play sits over the card's corner. |
| V4 | Fixed (badge rows 22 px; the preview's row port was also stale). |
| V7 | Fixed in `shell.slint`; seen only in the code, the preview has no palette scene. |
| V2, V5, V6, M5 | Open (phase 4/5 of the plan). |
