# Native UI replan (R0-R3)

Why: U0-U10 passed their gates headlessly, but the owner drove the real window and it is far from the webview UI:
double-click to act, stale repaints and ghost text, overlapping cards, truncated chips, wrong popup offsets, stuck
Modpacks list, broken Instance and Horizon pages. The ledger proved structure, not looks. The new bar is **visual
parity with the webview, checked in the real window by screenshot**, with low RAM (idle Home <= 120 MB).

Rules for every session (put at the top of each prompt):
- Work from the shared tree `/mnt/storage/VortexMC/GITCLONE/VortexMC/.claude/worktrees/vortexmc-native-ui-port-840932`
  (branch `claude/vortexmc-native-ui-port-840932`); make your own worktree from that branch, merge back with the ONE EXTRA
  TREE procedure in `docs/native-ui/PROMPTS.md`. Never push, never `-D`/`--force` deletes, no Claude co-author trailers.
- Every cargo call through `/tmp/claude-1000/cb.sh` (memory-capped, serialised). Never end a turn while a build runs:
  block on a foreground poll loop. Delete your target dir after merging.
- Done means: real-window screenshots of your pages, next to the webview reference, look the same to a person; fmt, clippy
  `-D warnings`, tests for your crate, `cargo xtask uiledger check`; RAM not worse. Show the screenshots in your report.
- Never mark a ledger row `verified` without a real-window screenshot. Do not dispute a layout to avoid work; ask for
  help in Decisions.md only for true platform limits.

## R0 Foundation (one session, blocks the rest)  ~ first
1. Screenshot harness: `cargo xtask uishot <page|all> [--layout X] [--size WxH]` that launches the native window, drives
   it to each page (palette or bridge nav), saves PNGs under `docs/native-ui/shots/native/`. Same for the webview build
   (`vortexmc` without `--native`) into `shots/web/`, plus a side-by-side/diff PNG. This is how everyone checks work.
2. Root causes: stale/ghost repaint (RepaintBufferType, dirty regions, page switch invalidation), the click-twice bug (first
   press ignored), scroller clipping, layouts that do not size to content, text elision and wrapping rules, one popup/anchor
   primitive that positions correctly, icon decode failure falls back to a placeholder and never blocks a list.
3. Shared kit pass: Button, Chip, Card, Row, Tabs, Pill, IconButton, Field, Popup, Scroll with measured sizes matching
   `vortexmc/ui/css` tokens (spacing, radii, font sizes, weights); one reference page "kit gallery" compared to webview.
Exit: Home and Discover look right in side-by-side shots; click once works everywhere; no ghosting while switching pages.

## R1 Parallel page work (after R0 merges; at most 2 sessions at once; each owns its own .slint/.rs files)
- A Shell chrome: sidebar, titlebar, page header, toasts, dialogs host, splash, palette, Home page.
- B Discover: Mods/Modpacks/Shaders/Resource/Data tabs, filters, Install-to popup, result cards, detail drawer, Modpacks
  loading bug, skeletons, infinite scroll.
- C Instances list + Instance page (Overview, Mods, Worlds, Screenshots, Console, Health, Settings, Appearance), the "..." menu.
- D Horizon page and Horizon mods, build log (virtualised), channels, profiles.
- E Accounts, Skins, Settings (all sections), Appearance, theme/wallpaper/glass.
- F Layouts (Prism, XMCL, Crit, Leather) and their per-layout pages, plus keyboard/shortcut hosting.
Each: port the page from `vortexmc/ui/js/pages/*` and `css/*` faithfully (spacing, icons, states: hover, focus, disabled,
empty, loading, error), side-by-side shots at 1100x760, 1600x900, and narrow 900x600, light/dark/accent variants.

## R2 Integration QA (one session)
Sweep every page x layout x size with `uishot`, diff against webview, fix residue. Real input: click once, keyboard only,
resize, HiDPI 150%, long lists, 30-minute soak, RAM (`uiram`). Fix `housekeeping` "no reactor running" panic.

## R3 Owner review and cutover
Owner drives it; fix list; then `CUTOVER.md` steps, installers (`cargo xtask package --native`), delete `vortexmc/ui`.

---

# Prompts

## Preamble (paste first in each)
You are porting the VortexMC launcher UI from the webview (`vortexmc/ui`, HTML/CSS/JS) to the native Slint UI
(`crates/vx-ui`, software renderer, `crates/vx-shell/src/native.rs`). Backend is frozen. The earlier port passed its tests
but the real window looks wrong (owner screenshots in `docs/native-ui/owner-shots/`, if present). Read
`docs/native-ui/REPLAN.md` (rules, phases) and `docs/native-ui/Decisions.md`. Low RAM beats everything else; customisation
must stay. Check your work only by real-window screenshots next to the webview ones (`cargo xtask uishot`, from R0).

## R0 prompt
Do R0 above. First reproduce: launch `target/release/vortexmc --native`, drive it with xdotool/ydotool or the Slint test
backend, screenshot Home, Discover, Instance, Horizon. Build `uishot`, then fix the root causes in the order given and merge
after each small step so R1 can start as soon as the harness and repaint fix land. Report with before/after shots.

## R1-A prompt
Do R1-A: shell chrome and Home. Match `vortexmc/ui/js/shell*`, `titlebar.js`, `pages/home.js`, css for the sidebar,
header, hero card with skin render, stats, changelog, servers, downloads card, tips; fix overlap, clipping, grid widths.

## R1-B prompt
Do R1-B: Discover. Match `pages/discover*.js` and css: tabs, filter chips (full labels, wrapping), Install-to popup and
its anchor, result grid with fixed card height, detail view, empty and error states. Find and fix why Modpacks never loads.

## R1-C prompt
Do R1-C: Instances list, Instance page, all tabs, the "..." menu and its dialogs. Match `pages/instance*.js`.

## R1-D prompt
Do R1-D: Horizon page, Horizon mods, build log (virtualised, monospaced, compact rows), channel and profile controls.

## R1-E prompt
Do R1-E: Accounts, Skins, Settings (every section and control), Appearance, wallpaper/glass/theme editing.

## R1-F prompt
Do R1-F: the four layouts and their per-layout pages, the palette, shortcuts, window dialogs. Compare each layout with the
webview in `shots/web/`.

## R2 prompt
Do R2 above. Own the full sweep, the regressions list, real-input QA, HiDPI, soak, RAM, and the housekeeping fix.

## Layout fidelity gate (owner requirement, added 2026-11-17)
Each layout (Prism, XMCL, Crit, Leather) must be a **1:1 replica** of its reference. Reference screenshots and specs are in
`/mnt/storage/VortexMC/GITCLONE/VortexMC/docs/layouts/{prism,xmcl,Crit,Leather}/` (Reference/*.png, FIDELITY.md, PLAN.md,
ASSETS.md). Before a layout session reports, it compares its native shots (`cargo xtask uishot <page> --layout X`) with
those reference PNGs and the layout's FIDELITY.md, fixes every difference (spacing, sizes, colours, icons, fonts, states),
and lists any remaining difference in its report. The orchestrator re-checks each layout against the references before the
next step starts.
