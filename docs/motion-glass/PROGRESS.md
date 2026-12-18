# Motion and glass work: progress

Branch: `claude/project-thread-is4tkb`. Plan: `PLAN.md`. Rules: `../PROJECT-RULES.md`.

| Stage | What | Status |
|---|---|---|
| 1 | Project rules in repo; Wave 0 foundation (spike, motion tokens, Motion style setting, `widgets/motion.slint`, Glass v2) | done 2026-12-18, owner checked in |
| 2 | Wave 1: workers A–M (controls, header, pages, bug fixes) | done 2026-12-18 (all 13 workers + header head wiring), CI gate passed |
| 3 | Wave 2: integrate, CI gate, Linux + Windows screenshots, motion strips, PR to main | in progress: extras done (launch sequence, wallpaper drift/crossfade, glass cursor light, toasts, BouncyScroll, splash, empty states, header ring/bell, skin wave/walk in new crate vx-ui-skin-motion); motion strips via scripts/motion-strip.sh; next: GitHub Linux+Windows screenshots, review, PR to main |

## Spike result (Wave 0a, transform-scale)

`transform-scale`, `transform-scale-x` and `transform-rotation` are ignored by the Slint 1.19.1 software renderer in this build: a rectangle with `transform-scale: 0.5` (with and without children, and with a fixed origin) draws at full size, and a rotated one draws unrotated. Scaled shapes therefore render wrong, so the fallback is in use: `Pressable` insets its body's x, y, width and height by `(1 - scale-down) * 50px` per side while held (2 px for the 0.96 button, 1 px for the 0.98 card), animated with `ControlStyle.press` / `release`. `Pop` grows the same way (anchor-point geometry, 0.94 to 1). `Ripple` animates its own width and height (the centre kept by x and y) instead of scaling. Children of these components must lay out with relative sizes (`parent.width`), or they will not follow the body. Evidence: `Motion@lab` frames, `/mnt/project-files/motion-stage1/motion-lab.png`.

## Notes for whoever continues

- After each stage: commit with `scripts/vcommit.sh`, push the branch, report to the owner, wait for their check-in.

## Stage 1 notes for Stage 2 workers

- Use `Pressable`, `Ripple`, `Pop`, `Reveal`, `SectionSwap`, `HoverLift`, `FocusRing`, `Shimmer`, `CountUp` from `ui/widgets/motion.slint`. Do not rely on `transform-scale` (ignored by the software renderer).
- `SectionSwap` must be keyed caller-side: `for k in [key]: SectionSwap { direction: 1; ... }`.
- Glass: `FrostPanel` has new `hovered` and `grain` props; `GlassControl` (`ui/widgets/glass-control.slint`) is for controls. Slint `a.mix(b, f)` keeps `f` of `a`.
- Header worker: set `tint-scale: 0.7` on the `Glass` in `chrome/header.slint`.
- Settings content panel uses `frost-alpha-strong` and still reads fairly dark; revisit in Stage 2 if the owner wants it lighter.
- New config key `ui.motion_style` changes the bridge golden files in `tests/golden_bridge/`; any new config key must be added there too.
- Tour screenshots of Settings need `VORTEXMC_UI_TOUR_MS=15000` in a debug build, and each run needs its own `VORTEXMC_HOME` (single-instance lock).

## Stage 2/3 notes

- Shared build dir trick: `CARGO_BUILD_BUILD_DIR=/home/user/target-shared` + per-worktree `CARGO_TARGET_DIR`. After deleting worktrees, stale build-script/test paths (CARGO_MANIFEST_DIR) can break tests: delete `build/vx-*` in the shared build dir and rebuild.
- Known gaps: Home hero wave not wired (vx-ui-pages at the 4000-line cap); toast action buttons only close; glass cursor light grabs presses on empty panel area (can't drag-scroll a parent from there); wallpaper drift CPU cost not yet measured; some non-Inter glyphs remain in pages (see worker X8 list: instance/dropdown ⌄, content ◆☆▢, horizon_bar ✓, versions ↑↓, rows ◇).
