# VortexMC motion polish: proposal

Status. Stage 0 is done (tests/frame_time.rs, with a p95 frame-time budget). Stage 1 is done (the Slide wrapper, 10 px, rich motion only). Stage 3 is done, including the 3b tilt, which was kept because the frame-time check passed. Stage 4 is done. Stage 5 is done for the toast. Stage 6 is done (the Btn swap and flash, and the launch fill hold). Motionless means no movement at all.

**Ground rules:** no layout, feature or behaviour changes. Clicks work at once, even mid-animation. Movements last 120-250 ms. Only the VortexMC layout changes. Reduced motion turns it all off, Lite halves it. No splash logo animation. Theme chips are handled in the bug 3 work.

## What the CPU renderer cannot do

| Wanted | Reality | What this plan offers instead |
|---|---|---|
| 3D card tilt with glare | Not possible: it cannot rotate or skew | Cards lift and lean a couple of pixels toward the cursor |
| Buttons that shrink and spring back | Not possible: it cannot scale | Buttons dip 1-2 px when pressed and spring back |
| Spinning icons (gear, refresh) | Rotation is not drawn | Icons nudge or slide |
| Soft shadows, blur | Not drawn | The existing layered fake shadow, border highlights |

No frame time has ever been measured in this app, so every "risk" below is an estimate. Stage 0 fixes that.

## Shared system

- **Speeds:** reuse the existing four: 90 ms (press), 150 ms (hover), 220 ms (pages, popups), 360 ms (not used for anything new).
- **Curves:** three that already exist, plus one springy one for the release after a press (slight overshoot). Slint cannot store a curve in one central place, so each is written where it is used, copied from one commented list in `motion.slint`.
- **Reusable pieces** (in `motion.slint`):
  - `Slider`: a highlight that glides to the selected tab.
  - `Press`: the dip, spring-back and hover lift. Only the drawing moves; the clickable area stays still.
  - `Appear` (exists): gains a small slide direction and a start delay.
- **How other layouts stay unchanged:** one switch, "this is the VortexMC layout and motion is on". Several screens and buttons are shared with Prism, XMCL, Crit and Leather, so every new effect sits behind that switch and defaults to today's behaviour. Proof for each stage: preview pictures of the other layouts stay pixel-identical, and their hover, press and page changes are checked by hand.
- **Memory:** a few numbers per button or card. No screenshots of old pages, no new images. Expected change is too small to notice (idle Home is about 67 MB today); checked in stage 0 and at the end.

## Stages

Effort: S = small, M = medium, L = large.

### 0. Groundwork and measuring. Build (needed for the rest)
- **You see:** nothing new.
- **Does:** adds the VortexMC switch and the shared pieces; measures frame times and memory on your PC with a build made on GitHub.
- **Pass mark (proposed):** animation frames stay under 8 ms (smooth at 120 Hz) at your window size. An effect that misses it gets reduced or cut. Screens scaled to 150% draw over twice the pixels, so say if you use that.
- **Files:** `motion.slint`, `theme.slint`; possibly `shell.rs`.
- **Risk:** none. **Effort:** S.

### 1. Moving around. Build
- **You see:** the top bar highlight and accent line glide from tab to tab. The same glide on instance page tabs, filter pills and the Settings side menu. A new page slides in about 10 px from the side you are heading, while fading in.
- **Not included:** the old page sliding out. It would need a window-sized copy in memory, so the old page still disappears at once.
- **Files:** `layouts.slint`, `shell.slint`, `vortex_instance.slint`, `vortex_instances.slint`, `u6.slint`, `settings.slint`, `kit.slint`; `router.rs` already knows the direction and only needs to pass it on.
- **Risk:** glide: low. Page slide: **medium**, because the whole window redraws for about 220 ms. If it stutters, pages keep today's plain fade. Memory: none.
- **Effort:** M.

### 2. Button feel. Build
- **You see:** buttons dip when pressed and spring back. Main buttons lift 1 px on hover. Arrows and chevrons nudge in their direction, download icons dip. Switches settle with a slight bounce. Window buttons (minimise, maximise, close) respond to the press. The big Play button also leans up to 3 px toward your cursor.
- **Files:** `motion.slint`, `kit.slint`, `shell.slint`, `pages_u4.slint`.
- **Risk:** low, only small areas redraw. Memory: none.
- **Effort:** M.

### 2b. Light sweep across main buttons. Skip
- A shine passing over the button on hover. The renderer draws gradients with square corners, so it would spill past the rounded edges. Hiding that costs more than the effect is worth.

### 3. Cards. Build
- **You see:** instance cards, Discover cards and Home tiles rise about 3 px on hover with a brighter edge, and the round Play button on a card slides up into view.
- **Files:** `vortex_instances.slint`, `u6.slint`, `pages_u4.slint`.
- **Risk:** low to medium, one card redraws at a time. Memory: none.
- **Effort:** M.

### 3b. Cards lean toward the cursor (the tilt substitute). Try, keep only if it measures well
- **You see:** while you move over a card it drifts up to 3 px after your mouse. It is a gentle parallax feel, not the old 3D tilt.
- **Files:** same as stage 3.
- **Risk:** **medium**, the card redraws on every mouse move. Memory: none.
- **Effort:** S on top of stage 3.
- A soft light following the cursor is **skipped**: it costs more per move and has the same square-corner problem as 2b.

### 4. Lists arriving. Build
- **You see:** when you open Home, Instances or Discover, the first six or so tiles or cards fade and rise one after another, all done in about a quarter of a second.
- **Limits:** only on opening a page. Scrolling, searching and background refreshes do not replay it. Cards are clickable from the first frame. (This was skipped before because lists were rebuilt on refresh; they now update in place, but the long Instances grid creates cards while scrolling, so the effect is allowed only just after the page opens.)
- **Files:** `motion.slint`, `vortex_instances.slint`, `u6.slint`, `pages_u4.slint`.
- **Risk:** **medium**, several cards redraw together. Memory: none.
- **Effort:** M.

### 4b. Cards gliding to new places after sorting or filtering. Skip
- The grid is built row by row, so cards moving between rows would need it rebuilt differently. Large effort, real risk to scrolling.

### 5. Menus, popups and dialogs opening. Build
- **You see:** menus slide out from the side of the button that opened them, dialogs rise about 8 px into place, the search palette drops in, notifications slide in from the edge. All of these already fade; this adds clearer direction.
- **Files:** `kit.slint`, `shell.slint`, `u6.slint`, `instances.slint` (shared dialogs, behind the switch).
- **Risk:** low; dialogs medium if the dimmed background redraws with them. Memory: none.
- **Effort:** S.

### 5b. Menus, popups and dialogs fading out when closed. Skip for now
- Today they vanish at once. Fading out means keeping a closed popup alive for a moment and making sure it cannot catch clicks or keys, for every kind of popup. Highest chance of new bugs, and an instant close already feels snappy. Can be revisited, starting with notifications only.
- **Files:** `kit.slint`, `shell.slint` and the Rust code that opens and closes them. **Risk:** low frames, small memory. **Effort:** L.

### 6. Pressing Play. Build
- **You see:** on Home, the Play button's text and icon slide over to "preparing", the fill grows smoothly, each preparation step pops in as it completes, and when the game starts the button gives one brief colour flash as the running panel fades in. Same places and sizes as today; failure appears just as clearly.
- **Files:** `pages_u4.slint` (also used by XMCL, so behind the switch), `motion.slint`.
- **Risk:** low. The launch itself is never delayed. Memory: none.
- **Effort:** M.

### 7. Always-moving "life". Skip
- Breathing glow on Play, drifting background art and the like keep the processor busy while you do nothing, and can steal time from the game. The app already has a walking figure, a pulsing live dot, rolling numbers and loading shimmer. The "life" in this plan comes from reactions to what you do (stages 2, 3 and 6).

## Recommendation

| Stage | Recommendation |
|---|---|
| 0 Groundwork and measuring | Build |
| 1 Moving around | Build |
| 2 Button feel | Build |
| 2b Light sweep | Skip |
| 3 Card hover | Build |
| 3b Card lean | Try, keep if smooth |
| 4 Lists arriving | Build |
| 4b Sort/filter glide | Skip |
| 5 Popups opening | Build |
| 5b Popups closing | Skip for now |
| 6 Pressing Play | Build |
| 7 Always-moving effects | Skip |

Suggested order: 0, 2, 1, 5, 3 (with 3b), 6, 4. You try each one in a real build before the next starts.

## Also worth knowing

- "Reduced motion" means the setting inside VortexMC. The app does not read the system-wide setting; adding that would be a feature, so it is not in this plan.
- Hover and press motion that already exists has never been watched in a running build, only in still pictures. Stage 0 includes that look.
