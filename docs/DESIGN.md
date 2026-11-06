# VortexMC design system (M14, motion M15 + P3, accessibility M18, themes P1, final pass P9)

One system, no exceptions: **tokens only, existing components only, every state designed, motion tokens only.**
`tests/test_design.py` enforces the mechanical parts (raw colors, timings, spacing, radius, what animates, contrast, icons, fonts, licenses).
See it live: Settings > About > Design gallery (`#/design`), with a theme switcher and live contrast numbers.

## Files
| File | Holds |
|---|---|
| `css/fonts.css` | Onest, Bricolage Grotesque, Atkinson Hyperlegible Next, Inter: variable, latin + latin-ext, vendored in `assets/fonts/`, OFL |
| `css/tokens.css` | type, spacing, radius, accent ramp, neutrals, semantic colors, elevation, layout, glass tokens |
| `css/motion.css` | durations, easings, `--motion-scale`, keyframes, reduced-motion rules |
| `css/themes/*.css` | per-theme color overrides only (dark is the default in tokens.css) |
| `js/color_core.js` | classic script before preboot: OKLCH math, tint, accent fill, neutral table, `cssVars(ui)`. No DOM |
| `js/theme_audit.js` | contrast guard `auditLook(ui)`; pure |
| `js/preset_engine.js` | switch, save, bind presets |
| `css/appearance.css` | look thumbnail, preset chip and list, theme editor, sheen |
| `css/base.css` | reset, typography roles, shell, page structure, layout helpers |
| `css/buttons.css` `forms.css` `surfaces.css` `feedback.css` `data.css` `menus.css` `pickers.css` | components (P2) |
| `css/glass.css` | glass surfaces (M13) |
| `assets/icons.svg` | Lucide sprite built by `tools/build_icons.py` from `tools/icons.txt` |

## Tokens
- Spacing (4px base): `--space-1..7` = 4, 8, 12, 16, 24, 32, 48. No raw px of 4 or more in padding, margin or gap.
- Type: `--fs-xs..3xl` = 12, 13, 14, 16, 20, 28, 40; weights 400, 500, 600; `.t-display .t-title .t-heading .t-subheading .t-body .t-small .t-caption .t-eyebrow`; `.num` for tabular figures.
- Radius: `--radius-sm|md|lg|pill`. `--radius` is the user's corner setting; sm and lg follow it.
- Elevation: `--shadow-1` resting cards, `-2` raised, `-3` popovers and toasts, `-4` dialogs. Themes set only `--shadow-rgb` and `--shadow-k`.
- Color: `--bg --surface-1 --surface-2 --surface-3 --surface-solid --border --border-strong --text-1 --text-2 --text-3`; semantic `--status-danger|success|warning|info` with `-soft` tints and `--on-danger`; accent ramp `--accent-50..900` mixed from `--accent` in OKLCH (400 = the accent), plus `--on-accent`, `--accent-soft`, `--accent-text` (accent as text or a thin line) and `--focus`. Old names work through compat.css until P9. New code uses the new names.
- Contrast (tested for every theme and preset): text and semantic colors 4.5:1 on every surface (also on their own 10% tint: 14% left danger at 4.3:1 on surface 3 with the approved palette), `--border-strong` 3:1, accent text for every swatch in Settings 4.5:1, in every theme and at every tint. `auditLook()` applies the same rules to any custom look: a failing look previews but cannot be saved, exported or imported. Control edges use `--border-strong`; `--border` is decoration only.
- Motion: `--dur-1..4` = 90, 150, 220, 360 ms, each times `--motion-scale` (0 when reduced). `--ease-standard|out|in|spring`. Only transform and opacity animate. Hover and pressed use a state layer (a `::before` whose opacity goes to `--state-hover` / `--state-press`).

## Components and states (rebuilt in P2)
Every component has default, hover, focus-visible, pressed, disabled and, where it applies, busy, progress, success, error, empty and offline. The gallery (`#/design`) shows them pinned side by side (`.is-hover`, `.is-focus`, `.is-active` force a state for the gallery only) and live.
- Buttons (`buttons.css`, `ui.js`): `.btn` + `-primary -secondary -ghost -danger -danger-quiet`, `-sm -lg -icon -block`, `.btn-group`, `.btn-split` (`splitButton`), `.btn-toggle` (`toggleButton`, aria-pressed). `setButtonState(btn, state)`: busy = the label fades and a spinner takes its place, `{progress}` = a fill grows inside and the label stays, success = a check springs in then the label returns, error = a nudge. Width never changes. Primary is the only filled amber thing: a lit top edge and an accent-tinted shadow.
- Fields (`forms.css`, `controls.js`, `inputs.js`): `.input .textarea`, `.input-box` (icon, clear button, focus ring that grows), `.float` (floating label), `.stepper` (`numberStepper`: hold to repeat, arrows, Page keys), `.field` with `-hint -error -ok`. Read only is a dashed edge.
- Select (`select.js`): the native `<select>` stays underneath as the value; the face is ours and the list is a menu with `role=listbox` (search from 10 options, type to jump on the closed face). `listbox()` is the same engine with groups, meta lines and badges.
- Choices: `.check` (checkbox with indeterminate, radio), `.toggle` (thumb stretches toward its target while pressed), `.slider` (value bubble, spring thumb, `format`), `.segmented` (a neutral raised tile glides to the choice), `.tabs` (an ink line glides; `swapPanel` brings the panel in from the side of the picked tab), `.choices` cards.
- Menus (`menus.css`, `menu.js`, `float.js`): `openMenu`, `menuButton`, `contextMenu`, `openPopover`. They grow from the trigger (`--menu-ox/oy`), the first 8 rows stagger in, a pill glides to the active row, typeahead, arrows, Home/End, Enter/Space, Right/Left for submenus, Esc and outside presses close the top layer only, focus returns to the trigger, closing is a step faster than opening. A keyboard-driven menu also rings the active row. Always solid: they float over glass.
- Overlays: `openDialog({shape})`: modal grows from its opener, `wide`, `drawer` (right edge), `sheet` (bottom); the backdrop blur (`--overlay-blur`) is static, only its opacity moves; focus returns to the opener. Toasts: spring in, FLIP stack, a life line that pauses with the timer, swipe to dismiss, `toast.info|success|warning|error`, Undo with Ctrl+Z. Tooltips (`tooltip.js`): `--tip-delay` wait, one at a time, warm hand-over along a toolbar, flipped below when there is no room, fixed so they never widen a page.
- Feedback (`feedback.css`): banners (`info success warning danger offline`, dismissible), badges (dot, `live` breathing dot, count), chips (filter, removable), progress bar (`is-paused is-error is-done`, `.progress-meta`), progress ring (`progressRing`), skeleton, empty state (`tone: '' | danger | muted`), `.kbd`.
- Data (`data.css`): `statTile` with an odometer (`odometer`, `setOdometer`: digits roll, screen readers hear the value once), `.kv`, `.table` (`aria-sort`, selected row), `.list-row` (hover, selected, disabled, error, loading), `avatar()` (skin face, or our default skin's face; status dot; ring), `.log`.
- Pickers (`pickers.css`): `colorPicker` (saturation/brightness field with arrow keys, hue strip, hex, recent colors kept in this browser only), `colorField` (swatch that opens it), `dropzone` (holds, rejects the wrong type while dragging, busy ring, done, error).
- Page: `.page`, `pageHeader`, `.section-head`, `.card` (+ `-hero -flat -raised -inset -interactive`, selected and disabled).
- Glass themes: major layers only (sidebar, top bar, cards, dialogs); menus, popovers, toasts, rows and nested cards stay solid.

## Motion (M15)
Public surface: `js/motion.js` (pages import from it only). Tokens come from `css/motion.css`; scripts read the resolved values through `motion/tokens.js`, so nothing is duplicated. Reduced motion (setting or OS) makes every effect an instant change.
| Pattern | Use | How |
|---|---|---|
| Page transition | router | old page dims at once (`.page-leave`, `--dur-1`) and is replaced as soon as the next is ready (budget < 100 ms, nothing waits for it), new page enters (`.page-enter`): siblings rise in with a stagger, a child page slides in from the right (`.is-forward`), going back from the left (`.is-back`) |
| Loading | `loadingGate({show})` | no skeleton under 120 ms, and one that appeared stays 300 ms (`LOADING_DELAY_MS`, `LOADING_MIN_MS`); the old content stays until then (Discover dims it with `.is-stale`) |
| Lists | `flip(scope, mutate)`, `removeItem(scope, el)`, `enterItem(el)`, `stagger(children)` | items carry `data-flip="<unique key>"`; kept items slide (transform), new ones rise in, removed ones fade then the gap closes; an interrupted move continues from where the item is |
| Small swaps | `swapContent(el, ...nodes)` | new content rises in (`.is-swapped`); used by the Play button and state badges |
| Numbers | `numberEl(v, {format})`, `setNumber(el, v)` | digits tween over `--dur-4`; a screen reader hears only the final value |
| Launch flow | `playButton()` | Play, Preparing (bar along the bottom, press = cancel), Stop; fixed width; a crash plays `.nudge` once |
| Overlays | dialogs, toasts | dialogs play `.is-closing` before closing (Esc too); toasts fade out and the others slide |
Rules: only `transform` and `opacity` animate (the number tween changes text only); scripted `.animate()` exists only in `motion/*` (`flip.js`, `animate.js`); no raw durations in script; every looping animation must be listed in the reduced-motion block of `motion.css` (a test checks). Popovers and the account menu still only animate in.
Gallery: `#/design?tab=motion` has each pattern with replay buttons.

## Motion engine and alive layer (P3)
Public surface is still `js/motion.js`. Added: `animate(el, to | frames, {dur: 'd1'..'d4', ease: 'standard'|'out'|'in'|'spring'})` (one keyframe = start from where the element is, so a newer call interrupts smoothly), `sharedTransition(from, change)` (View Transitions; the target carries `data-shared`), `reveal(container)` + `revealOnScroll(el)`, `tilt(el)`, `magnetic(el)`, `liveGlow()`, the spring (`SPRING`, `CRITICAL`, `springAt`, `springCurve`, `stepSpring`, `atRest`). CSS hooks: `.mi-turn .mi-settle .mi-pop` (icon micro-motion), `.cv-auto` (content-visibility), `.live-glow`.
| Piece | Where | Rule |
|---|---|---|
| Spring | `motion/spring.js`, `--ease-spring` | stiffness 576, damping 35, mass 1: 3.5% overshoot (P0 said 3.8%; the closed form gives 3.5), settles in 414 ms. CSS gets it as `linear()` (32 samples, printed by `springCurve()`, a test keeps them equal) behind `@supports`; older engines keep `cubic-bezier(0.3, 1.3, 0.55, 1)`. Pointer followers step the same spring frame by frame, critically damped so they never pass their limit |
| Pointer effects | `motion/pointer.js`, one `pointermove` listener | magnetic pull on `.btn-primary` and `[data-magnetic]` (radius at most `--magnet-max` 4px, via the `translate` property so the CSS press scale still composes), tilt on `[data-tilt]` (at most `--tilt-max` 4deg plus a 2px lift and a glare child), sheen band on primary buttons (a `.btn-sheen` child added on first hover; one sweep per hover). `will-change` only while moving. Mouse and pen only |
| Ambient layer | `alive/{ambient,scene,color}.js`, `.ambient` | one fixed layer behind `.app`, one loop, two canvases: three slow lights (`--ambient-a/b/c`, 70-130 s Lissajous paths, fixed, not random) and the cursor spotlight (`--ambient-spot`) on a 160px-wide canvas stretched by the compositor at 8 fps (30 while the spotlight moves); particles (`--particle-ember/dust/snow`) on a half-resolution canvas made only when they are on, dirty-rect cleared, 24 fps. After 6 s without input the loop leaves rAF for a timer, so an idle window produces no 60 Hz frames. `--ambient-strength` per theme: dark 0.4, light 0.5, glass 0.9 to 1, AMOLED and high contrast 0 (no spotlight either; high contrast has no particles) |
| Budget | `alive/budget.js` | 80 particles for the whole app; the Home hero (priority 1) is served first, the ambient canvas shrinks while the hero needs more |
| Pausing | `alive/power.js` | hidden, unfocused, or battery saver (discharging at 20% or less, Battery API; none on WebKitGTK) stop the loop |
| Auto-degrade | `alive/fps.js`, `alive/flags.js`, `ui.degrade` | three 1 s windows under 45 fps in a row = one step (measured only while the app is in use, grace 1.5 s after resume, cooldown 4 s, gaps over 1 s ignored, never while a game runs): 1 particles off, 2 parallax and pointer effects off, 3 blur off (preboot sets `data-transparency=reduced`) and the light holds still. Saved, so a slow computer starts calm; a toast says it once (when leaving step 0); Settings > Motion and effects shows the step and turns effects back on |
| Lite | `aliveFlags()` | no canvas, no pointer effects, no sounds, no blur (same solid surfaces as reduced transparency), motion at half scale |
| Reduced motion | `aliveFlags()` | the light paints once and holds; no particles, spotlight, pointer effects; the breathing glow stops |
| Sounds | `js/sound.js` (`hero/sound.js` re-exports) | Web Audio only: click, toggle on/off, success, error, launch, ready. Off by default; `cue(name)` reads the setting; buttons, menu rows, tabs, switches and success/error toasts cue themselves (toasts fire `vx:toast`) |
Decisions:
- Lite now drops blur. Why: blur is the most expensive thing on WebKitGTK, and Lite is for slow computers. The glass look itself (tint, grain, edge) stays.
- The ambient canvas sits behind the whole app (z 1 under `.app` z 2), not only behind glass. Why: on solid themes the page background between cards is where the room's light shows; strength is per theme so AMOLED stays black.
- Auto-degrade is saved, not per session. Why: otherwise a slow computer stutters for three seconds at every start. The guard rides on the ambient loop, so it measures nothing when the ambient light is off (then nothing expensive runs anyway).
- The degrade toast has no action. Why: a toast action is an Undo (Ctrl+Z runs it), and restoring effects is not an undo.
- Tilt leans the hovered edge away from the viewer (pressing into it), glare on the hovered spot.

### P3 self-critique
Fixed: 1. the ambient canvas cost 7% of the main thread idle on software rendering (full-size clear + stretched copy at 15-30 fps); now 0.6% lights only and 2.1% with particles (compositor stretch, dirty rects, timer when idle). 2. a step down inside a frame started a second loop, so the guard counted double and never took step 2 (found by the browser test). 3. magnetic pull clamped per axis reached 5px on a corner (now a radius, critically damped while following). Also: the gallery readout stopped before it was shown; ambient colors were re-read on every frame of a slider drag (now every 120 ms at most).
Left for later: 1. The sheen band is injected into the button on hover; `button()` should build it (P4). 1b. The light theme's warm light reads beige rather than amber; acceptable, worth a look on a real panel. 2. The nav pill, nav icon micro-motion and card-to-page shared transition are hooks only until P4 and P6 put them on the shell and instance cards. 3. Ambient strength is tuned by eye on SwiftShader; on a real panel dark 0.4 may read stronger. 4. Click sounds cover every `.btn`; a quieter set (primary only) may feel better after real use. 5. Battery saver is a guess from level and charging; no engine exposes the OS saver flag.

## Accessibility and text (M18)
- Text: `t('area.key', {vars})` from `js/i18n.js`, strings in `js/i18n/en.json`; counts use `.one/.other` keys and `{count}`. Never build a sentence from pieces. Numbers, sizes, dates: `components/format.js` (Intl). `tools/check_strings.mjs` and `tests/test_i18n.py` enforce this; `&pseudo=1` makes text 40% longer. A string that is not shown (backend task name) carries `// i18n-ok`.
- Announce with `announce(text, {urgent})` (`components/live.js`), never by adding a live region to a page. Toasts and tasks already do. `#view` is not a live region.
- Popovers: `dismissable()` + `menuKeys()` (`components/popover.js`): Esc returns focus, arrows walk menus. Dialogs: `openDialog`.
- Long lists: `virtualList()` (`components/vlist.js`) for anything that can pass ~100 rows. Rows may vary in height; the focused row is kept.
- Targets at least `--target-min` (24px); focus ring `--focus-width`. Tooltips stay `display: none` until shown, `tooltip()` keeps them on screen.
- High contrast is a theme (`themes/high-contrast.css`): white on black, `--border` is white, 3px ring, no shadows. OS reduced transparency sets `data-transparency=reduced` in preboot.

## Packs (M7a)
Rows are `.list-row.mod-row.pack-row`: first line controls and text, second line badges. A list you can reorder needs three ways in: drag, up and down buttons, Alt+arrows; say the new place with `announce`, and keep focus on the moved row.

## Import wizard (M17a)
`importWizard()` (`pages/instances/importwizard.js`) is one dialog with steps; the review step is `reviewForm()` from `components/packreview.js`, the same review modpacks and zips use, with `extra` for what only that flow has. Rows are `.import-row` in a `.list`.

## Icons and fonts
`icon(name, size?)` from `components/icons.js`; names are Lucide names; sizes 16, 20 (default), 24; the stroke is 1.5px on screen at each size. To add an icon: add its name to `tools/icons.txt`, run `python tools/build_icons.py <lucide-static/icons>`, commit the sprite. A test fails if the UI names an icon that is not in the sprite. No emoji or symbol glyphs anywhere.
Fonts: `onest` default, `system` = Inter (the old default, kept valid), `atkinson`, `native` = OS UI font. `--font-display` (Bricolage Grotesque) is for `.t-display`, `.t-title` and the page title only. Licenses are in `THIRD_PARTY_LICENSES/`.

## Rules for new pages
Use the classes and builders above, tokens for every value, an icon from the sprite, a skeleton while loading, an `emptyState` and an `errorState` for the empty and failed cases, sentence-case microcopy. Nothing remote. Check the page in the gallery themes at 900, 1100 and 1400px.

## Home hero (M16a)
- Hero context is always dark: `.scene` re-points `--text/--surface/--border` to `--scene-*` tokens, so text works over any picture (scrim keeps ink-dim >= 4.5:1 on a white picture). Accent is scoped with `.accent-scope` + element `--accent`; only transform/opacity animate. Parallax layers sit in `.scene-picwrap` so the launch zoom does not fight them.
- Everything is switched by `heroPrefs()`; Lite sets `--motion-scale` .5 (never overrides reduced motion) and hides hero layers. Splash, ring and hero entry use motion tokens; reduced motion = instant.
- Player figure: halo (`--scene-glow`) behind, contact shadow (`--scene-shade-1`) under the feet, name tag pill with a pencil link to the Skin page. The flat figure is the same picture, never an empty box.

## Known gaps
- Since P2 select lists and the accent color picker are ours; the OS file chooser is still the system's (the dropzone opens it).
- Chromium only was run (headless, software WebGL). WebView2 and WebKitGTK are untested; see P9 > Not seen. `color-mix()` needs Chromium 111, Firefox 113 or Safari 16.2.
- All four fonts cover latin and latin-ext; other scripts fall back to the system font.

## UI overhaul direction (P0, locked in P1)
Approved by Pablo for P1. These values are now the CSS.
- Idea: one warm light in deep water. Neutrals are cold and very dark; amber is the only warm thing, so it acts as a light source, marking the one action on a screen.
- Neutrals, OKLCH hue 236, dark: bg `#081116`, surfaces `#0f1920 #172229 #202d34`, border `#2c3941`, text `#e8eef1 #b1bcc4 #93a1a9`. Light: bg `#f1f5f8`, surfaces `#fbfdfe #e9eff2 #dee5ea`, border `#ced6dc`, text `#162026 #444f56 #5a656c`.
- Accent, OKLCH hue 72: 400 `#f7a830` default, ramp `#fff1e1 #ffe3c1 #ffd097 #febc65 #f7a830 #e59608 #c07d05 #9b6400 #754b03 #53360a`. Light fill `#aa5f04`, light text `#854a0b`.
- Status: danger `#fd736f`, success `#52db9c`, warning `#ead956`, info `#6bc3f4`. Light `#aa292e #0c6944 #6c5901 #13618d`. Why yellow: an amber warning dot on an amber Play button cannot be seen. The spec's "amber" severity keeps its name in code and paints yellow.
- Lowest computed contrast: 5.29:1 (status on light surface 3). Filled amber takes `#081116` at 9.62:1; light accent takes white at 4.83:1.
- Type: Bricolage Grotesque (display role only), Onest (interface), Atkinson Hyperlegible Next (legibility option), Inter (kept, `ui.font` values stay valid), system. All OFL 1.1, checked in the packages; Onest, Bricolage, Atkinson and Inter have working `tnum`. Why not Inter by default: it gives the launcher no voice. Why not Hanken or Rethink: no `tnum`.
- Motion personality (P3 builds it), buoyant: keeps 90/150/220/360 ms and the three curves. Spring becomes `linear()` from k 576, c 35, mass 1, 3.8% overshoot; today's cubic-bezier overshoots 9.8%. Leaving is one step shorter, without spring. Travel 6 to 12 px, scale floor 0.94.
- Decisions: Play is always accent and the loader becomes a chip (P5 and P6; Play still takes the instance accent until then); Tide, Paper, Mist leave the list and users of them keep "My theme"; existing accents stay, amber is the default for new installs only.

## Themes, tint, glass, presets (P1)
- A look is flat values in `ui.*`, so first paint and every older reader need no record. Saved themes and presets are `{id, name, values}` in `ui.themes` / `ui.presets` (max 32); applying one copies its values. `ui.theme_id` and `ui.preset_id` only say what was picked.
- Tint moves a neutral's OKLCH chroma toward the hue and keeps lightness, with chroma room shrinking to zero at black and white. So text keeps contrast (tested at every 30 degrees, four strengths, three warmths, every theme) and AMOLED black stays black. High contrast ignores tint. It runs in script, not CSS, because relative color syntax needs newer engines than color-mix and the guard needs the same numbers.
- A light theme cannot put text on a bright accent, so `accentFill()` darkens the painted accent to reach 4.7:1 with white. `ui.accent` never changes. `#f7a830` paints the approved `#aa5f04`.
- Surfaces: `surface_style` auto, solid, frosted, glass; preboot writes `html[data-surface]`. Glass is no longer tied to a theme name. Popovers and the editor stay solid: they float over glass. Grain is 2%, one 128px tile. Sheen is one element moved by transform.
- Session layers (`setLayer`): a bound instance preset and the auto tint paint over the saved look and are never saved, so Settings always shows the player's choice.
- Crossfade: `crossfade()` in theme.js, View Transitions at `--dur-3`, else a veil in the old background. No layout change, so nothing jumps.
- UI scale is CSS `zoom`; `.app` divides it back out of 100vh and preboot caps it so the page never lays out under 900px.
- Files: `.vortextheme.json` (version 2, flat, version 1 still imports), `.vortexpreset.json`. 256 KB, values only, unknown keys refused, names plain. `bg_image` and `theme_id` never leave the machine in a preset file. Contrast is checked in the UI; every value is checked in the backend.
- Upgrades: amber and Onest are for new installs. Stored colors become "My theme". Old presets Tide, Paper and Mist are gone from the list; old Ember, Moss and Dusk colors are kept the same way, because those ids now mean something else.

### P1 self-critique
Fixed: six amber Use buttons broke "one primary action" (now plain); the editor covered the page it previews (the page steps aside from 1200px); a changed preset showed only in a tooltip (dot on the chip). Also caught by tests: the palette dropped presets when instances arrived.
Left for later: 1. the accent picker is still the native color input and Settings font and backdrop are native selects (P2). 2. Presets take a full screen of rows above Theme; a card grid would be calmer (P8). 3. A preset's Home switches apply on the next visit to Home, not at once (P5). 4. Play keeps four colors until P5 and P6. 5. The window background before first paint is the theme's, untinted, so a strong tint shows one frame of the base color.

### Deferred from the brief
Tray menu entries (optional) and SVG refraction (optional) are not built. `skin_source` and panorama joins the preset values in P5, when those settings exist. Auto-degrade is P3.

## Component rebuild (P2)
- Decision: selected segments, chips and toggle buttons are lit with a neutral tile or an accent wash, never solid amber. Why: with amber as the only warm light, a filled amber segment next to a Play button made two primaries.
- Decision: the native `<select>` stays in the DOM under the face. Why: pages read `wrapper.firstChild.value`, set `.disabled` in code, and a test drives it with `select_option`; keeping it means no page had to change. The face follows value, disabled, options and aria-invalid.
- Decision: one menu engine for menus, selects, listboxes, context menus and the search list. Why: one set of keys, one entrance, one focus rule; `float.js` keeps a stack so Esc closes only the top layer.
- Decision: glides move by transform only. The segmented tile sets its width at once and slides; the tab ink is a 100px bar scaled to the tab. Why: only transform and opacity animate.
- Decision: the progress ring's arc and the menu glide's height change at once; only the bar fill, the ring's spin and the glide's position move. Same rule.
- Decision: avatars without a skin show the face of our own default skin (`hero/skin_default.js`), not a letter. Why: no placeholder avatars; the face is original.
- Decision: odometer digits ease out, not spring. Why: an overshoot shows a slice of the next digit through the clip.

### P2 self-critique
Fixed: 1. the open list's selected row wore the keyboard ring after a mouse click (now only when opened from the keyboard). 2. the odometer columns were squeezed to one line and the digits overlapped (flex stretch). 3. the indeterminate checkbox bar sat under the hidden check (grid cell), and the stepper stretched to the column width.
Left for later: 1. old popovers (account, preset chip, bell, task tray, play picker) still open without the engine and close without an exit (P4, P5). 2. The gallery previews one theme at a time; a side-by-side strip would need iframes of the app (heavy) or scoped themes (P9 if wanted). 3. Tooltips hide when the scroll container under them moves, also for a scroll the browser makes on its own. 4. Two native number inputs and three native file pickers remain on pages (P5, P6, P8). 5. Sheen sweep and magnetic pull on primary buttons are motion work (P3).

## App shell (P4)
- Idea: a window has one light in it. The slit on the rail's edge marks where you are and casts a little of its color on the pill; everything else in the shell stays neutral. Why: amber already means "the one action". As a position marker it is thin and on the edge, so it never competes with Play.
- Plan reviewed against the default: a floating rounded sidebar card with a filled accent item is what any launcher would get, so the rail stays flush to the window edge and the current item is a soft wash plus the slit. Top bar: no border at rest, no page title repeated large, a line only while content scrolls under it.
- Decision: width never animates. Rail and contents slide opposite ways by the same distance on the same curve (`rail.js`), and the icons are inset so they sit at the same x in both widths (`--nav-icon-inset`). Why: only transform and opacity move, and an icon that holds still is what makes the change readable. No spring here: an overshoot would show the gap at the window edge.
- Decision: shared axis follows the nav. Later tab: arrives from below (or the right with top tabs), earlier tab: from above. The old page stays out of the flow as `.page-ghost` for `--dur-2`. Why: the direction tells where you went; a ghost needs no snapshot, so it works on WebKitGTK too. View Transitions were rejected for this: one at a time, they would cancel the theme crossfade and the shared element. A skeleton and reduced motion swap without one.
- Decision: the drawn title bar is a separate 32px strip, default off. Merging it into the top bar saves height but would need a second layout for top tabs. Only `.titlebar-drag` carries `.pywebview-drag-region`, because any descendant of a region drags, buttons too. `easy_drag` is off: pywebview's default drags from everywhere.
- Decision: Windows gets no system edges when frameless (pywebview sets FormBorderStyle None, read in 6.2.1), so grips on the right, bottom and corner resize through the bridge. Left and top are not offered: they would have to move and resize in one step, which pywebview cannot do atomically.
- Decision: the top-bar menus join the menu engine, the bell and task tray become `panelButton`s. Why: one set of keys, one entrance, one exit; `float.js` already knows the stack.
- Decision: palette group names are sentence case without tracking. Uppercase labels were template chrome.
- Logo: three tapered arms around an open center, generated from a spiral. Reads at 16px. The mark is a mask, so it takes the accent in every theme and preset.

### P4 self-critique
Fixed: 1. the tools column overflowed left into the search field at 1400px (the third column now holds its content). 2. the shortcut read "CtrlK" as one word. 3. a page interrupted mid-entrance replayed its entrance as a ghost (entrance classes are dropped first).
Left for later: 1. child pages show a generic title ("Instance"); the name belongs in the bar once P6 owns that page. 2. The task pill shows no progress at a glance (P7). 3. An open dialog covers the drawn title bar's buttons, so the window cannot be closed from there until it closes. 4. Undo on a toast above a modal cannot be clicked, only Ctrl+Z. 5. Glass Dark's ambient light is strong behind a nearly empty page at 1100px (P3 values, worth a look with real content).

## Home (P5)
- Idea: the character is the page. One column in the hero: figure, name tag, Launch, quick row. The instance heading moves to a corner and the side column carries the rest, so nothing competes with the button.
- Decision: rotation is a Web Animation on transform, one strip per depth layer, painted once to a blob. Why: after the first paint the main thread does nothing, against a shader loop that would draw every frame and take a second WebGL context, which WebKit dislikes.
- Decision: the painted scene takes its colors from `--pano-*` tokens per time of day, read off a throwaway element. Why: a time of day is then only tokens, and the hero may not be in the document when it first paints.
- Decision: an equirectangular picture slides sideways instead of being reprojected, with its middle band shown. Why: near the horizon the bend is not visible and it costs no shader. Six faces use a CSS 3D box.
- Decision: Launch takes the app accent. A picture can still suggest one, and the rim light matches it. Why: one accent ramp (inventory finding 4). Instance marks are neutral for the same reason.
- Decision: head and body are two critically damped springs, stepped inside the model's own frame. The body is slower, and that lag is what sells the turn. The figure keeps rendering in an unfocused but visible window, so it can ease back and follow a cursor over it.
- Decision: the look target scales by the room on the far side of the window, then flattens: a full turn at the far edge, still alive near the face. Before, a fixed depth gave 45 degrees at best.
- Decision: quick actions are gone from Home; Add an instance is in the quick row, Discover and the data folder are one step away in the rail and the palette. Why: one primary action. Right now shows only while something runs.
- Decision: `hero_tint` lost its switch. Time of day follows the clock unless `pano_time` fixes it, and presets fix it (Ember dusk, Glass Dawn dawn, Deep Current night, Moss day, Monochrome night and no color, Dusk dusk).
- Decision: built-in presets leave `pano_id` and the skin values alone, as they do `bg_image`. Saved presets carry them.
- Works by OS: outside-window tracking on Windows (ctypes) and X11 with python-xlib; hidden on Wayland and macOS. Cube panoramas need `transform-style: preserve-3d`, which both webviews have.

### P5 self-critique
Fixed: 1. the name tag sat on the flat figure's head (it now uses the flat figure's own head line). 2. the update banner pushed the quick row below the fold (one row on Home). 3. Your servers filled a screen when empty (compact). Also found while testing: a picked skin source was lost when Apply ran before the queued save.
Left for later: 1. the contact shadow takes the scene's shade but not the backdrop's color. 2. The cape only shows from behind, so nothing on Home says it is on until you drag the figure. 3. Settings sliders apply on save, not while dragging, and Home is not visible beside them. 4. Equirectangular poles are cut off. 5. `.btn` Preparing has no visible cancel hint beyond its label. The changelog date is empty because the changelog has no released version yet.

## Instances (P6)
- Idea: every instance is a place, and a place has a skyline. Two ridges of square blocks and one small light, drawn from the id (`components/skyline.js`), the same on the card and the plate. The near ridge is the card's own surface, so the body grows into the land.
- Plan reviewed against the default: a launcher would give each instance a colored tile or a letter, then identical rounded cards. Letters do not separate "Modpack 1" from "Modpack 2", and color would break the one accent. The skyline gives identity with neutrals only; the light is the only part that takes a color, and only when something is happening.
- Decision: one tab model for Java and Horizon. Horizon has Worlds too (since P10a), without the Servers card or Back up instance. Tab id `mods` stays for both, so old links work; the label says Content on Java, Mods on Horizon.
- Decision: tabs are lazy and stay in the page, hidden. Why: cards redraw only `if (el.isConnected)`, so detaching one would freeze it while a game runs. A view gets `onShow` because a windowed list cannot measure while hidden.
- Decision: splits answer to the panel through container queries, default one column. Why: the rail changes the room the page has. An engine without them gets one column, which still works.
- Decision: grid and list are one element. Why: changing the view is then a FLIP of the same nodes, and state (chip, clock) needs no rebuild.
- Decision: the skyline uses a slice crop instead of stretching. Why: blocks stay square from a list thumbnail to the plate.
- Decision: filter and sort FLIP up to 60 cards and simply apply past that. One page-level watcher drives every card, so 500 cards do not carry 1,500 store listeners; the Play button keeps its own two.
- Decision: the loader lives in a drawer. Why: it is rare, it rewrites the instance, and five segments do not fit the side column.
- Decision: `applyMood` is gone. Why: approved in P0, Play is always accent; the loader is a chip.

### P6 self-critique
Fixed: 1. the running clock showed twice, a second apart (the plate keeps it on every tab). 2. played time sat on the plate and on a tile right under it. 3. a wall of "Hash verified" badges on every mod row (now a quiet icon; only problems use words).
Left for later: 1. On glass the near ridge is opaque, so it does not melt into a translucent card. 2. A list thumbnail crops the middle of the skyline, so the small light is sometimes outside it. 3. Overview has empty room under a healthy instance; a recent worlds strip would earn it. 4. The plate's status and Play are far apart at wide widths. 5. Grid cards use `content-visibility`, not windowing: fine for hundreds, untested past 500.

## Discover, content, downloads (P7)
- Idea: everything you add lands somewhere. The search is the page's one focal point, the target (the instance's skyline and name) stays in view, and an install happens inside its card.
- Plan reviewed against the default: a launcher would show a filter bar card, a grid of letter tiles, an amber Install on each result. Twelve primaries break "one primary action", and letters do not tell projects apart.
- Decision: Install is a plain button; amber stays for what a page asks of you (Resume, Update all). Decision: a project with no icon gets a five by five mirrored glyph from its id (`components/glyph.js`), neutral like the skyline.
- Decision: the card's action slot updates in place (`discover/results.js`, one page-level task watcher). The button fills with the real task progress, then swaps to Installed. Why: a redraw under the pointer loses hover, focus and scroll.
- Decision: filters stand beside results from 880px of page width and open under a Filters button below it. Why: they answer to the page through a container query, so collapsing the rail needs no second layout. Filters that narrow the list show as removable chips; ones set by the target do not, because the target says them.
- Decision: "CurseForge is not configured" moved from a card on top of every search to one line under Source. Why: a permanent notice was the loudest thing on the page.
- Decision: versions open in a drawer, for Discover, mods, packs and modpacks alike, so the list stays in sight.
- Decision: the Downloads pill is the state: icon when idle, ring and overall percent while running, warning or danger with a count otherwise. The panel splits step from rate by parsing the backend's `step · rate · eta` message; a message of another shape stays whole on the left.
- Decision: resource packs are two columns, ranked On and Available, so priority reads as a stack. Shaders lead with what is in use.
- Decision: row actions wait for hover or focus but keep their place. Why: floating them over the row covered Use and Update.

### P7 self-critique
Fixed: 1. floating row actions covered Use (found by a test, now reserved space). 2. mod names crushed to one letter at 1100px (names keep a minimum, marks wrap). 3. "Added by hand" beside "Not from Modrinth or CurseForge" said one thing twice.
Left for later: 1. The Horizon context strip wraps its controls to a second row at 900px. 2. Rate text comes from Python in English. 3. Discover has no project description page: the backend gives versions only, so the drawer shows the summary. 4. Glyphs read a little heavy on Light. 5. Finished rows in the panel have no "open" action, because a task does not say what it made.

## Settings, Accounts, system pages (P8)
- Idea: each page answers one question first. Accounts: who is playing (a 96px pixel face, the skin is the avatar). Security: am I safe (one seal, one sentence). Trash: what leaves when (a space meter, Leaving soon). Horizon: how far along am I (a track of real steps).
- Plan reviewed against the default: a launcher would give Settings a card per topic down one scroll, and Accounts a list of equal rows. Thirteen cards have no focal point; an active account in a list looks like any other. So Settings is an index with one subpage, and the player in use leaves the list.
- Decision: subpages live in the page with `?section=`, built on first open and kept hidden, like instance tabs. Why: routes are frozen, and a running install keeps its state. `focus=` links keep working through a map.
- Decision: search reads the real rows of every subpage. Why: a second index would drift. It builds all subpages on the first search only, so nothing loads until asked.
- Decision: settings rows read label left, control right, split by a hairline. Why: toggles line up on one edge and the eye scans one column. Sliders and lists take the right half.
- Decision: login states are pure views (`login_views.js`). Why: the dialog, gallery and mock panel cannot differ.
- Decision: no new backend event for "signing in". The login task's progress already moves at the real steps, so the dialog reads that.
- Decision: the Horizon gate has one message per cause. Why: "sign in" is wrong advice to someone signed in with an account that has no licence.
- Decision: steps carry numbers in the import track, not in Settings groups. Why: only one of them is a sequence.
- Decision: latency bars sit beside the text, never instead of it.
- WebKitGTK and WebView2: `:has()` and container queries are used; without them Settings stays one column and rows stay two columns, both usable. Not seen on either.

### P8 self-critique
Fixed: 1. Settings index stacked above the content at 1100px (a container query cannot style its own container). 2. Two amber buttons on a locked Horizon page (Install is plain while the gate is up). 3. Accounts with one player left half-empty rows (the two add panels sit side by side).
Left for later: 1. The active player's plate does not show the live 3D figure; a second WebGL context costs more than the moment is worth. 2. Security says "5 of 7 protections on" under "All protections are active" when two are off by choice; the words need a third state from the backend. 3. Settings' Home subpage is long. 4. The mock panel's outcome list shows raw kind ids.

## Polish and QA (P9)
- Decision: the compatibility shim is gone. 112 uses of the old token names were renamed in place (CSS and JS), `compat.css` deleted, and `tests/test_ui_compat.py` now fails on any old name and on any `var(--x)` without a declaration or fallback. Why: an alias that outlives its migration is a second name for every color, and the hero scope trap (UI_MIGRATION > Traps) existed only because of it.
- Decision: 19 dead rules removed (`.status-mark`, `.instance-marks`, `.hero-title`, `.btn-block`, `.card-foot`, `.card-raised`, `.cv-auto`, the old launch menu labels and others); the inventory script found no class using them. `content-visibility` stays on the components that need it (instance and content cards) instead of a utility nobody applied.
- Decision: the visible label starts every accessible name. The Home button says Launch, so its name is "Launch Fabric Daily", not "Play ..."; the search pill takes its name from its text; instance tiles from their content ("Mods 8", the odometer already speaks the value). Why: voice control users say what they see.
- Decision: dimmed text is a color (`--text-2`), never opacity. Opacity took an off mod's name to 4.1:1 in Dark and 4.4:1 in Light.
- Decision: a tab row that is wider than its box scrolls to the chosen tab (`reveal` in `tabs()`), and a segmented control wraps inside its cell. Found with the pseudo-locale (+40% text) at 900 and 1100 px.
- Decision: the first page's module is fetched while boot talks to the backend. Why: the page then usually lands before the skeleton delay; before, a slow first page paid the skeleton's 300 ms minimum on top (start-up went 480 or 880 ms, nothing between).
- Decision: Launch takes focus at start without a ring (`focusVisible: false`), so Enter launches and a mouse user sees no stray ring. WebKit ignores the option and shows the ring.
- Decision: names in theme and preset files lose direction and zero-width marks (`clean_name`), so "\u202eevil" cannot read as "live". Removed, not refused, so a saved list that holds one keeps loading.
- Copy: "played Sep 21 · 2.0 h played" lost its first "played"; Security says "Nothing needs attention" when some protections are off by choice (P8 left item 2).
- Mock: only Old School carries the duplicate mod now, so a seeded Home shows Ready, Needs repair and Running side by side instead of a wall of red (brief 3.7, realistic sample data). Instances whose id is not seeded keep it, so the tests that rely on it are unchanged.

### P9 self-critique
Fixed: 1. Home with the figure switched off (and every reduced-motion start with the skin off) put Launch over the title: the stage filled the column, without it the launch stack rose to the top (`margin-top: auto`). 2. 63 axe findings (label/name mismatches, two unnamed complementary landmarks on Settings, opacity contrast), now 0 in four themes. 3. The start-up tail described above.
Left for later: 1. Start-up is still slower than before the overhaul: about 600 ms against 410 ms to usable in mock mode (more modules and stylesheets, the bigger mock); route switches about 30 ms against 20 ms warm. 2. While the 3D figure is awake (12 s after any touch) it costs much more on software WebGL than M16a's did (74% against 51% of a core in SwiftShader); at rest it is 2.5% against 1.7%. A real GPU will make both small, but no one has measured it. 3. The gallery's 17 tabs scroll at 1100 px (dev page). 4. The painted sun is cut by the hero's left edge in the dusk scene. 5. Keyboard users get no ring on Launch at start until they press Tab (the price of item 6 above).

## World transfer and world trash (P10)
No new visual pattern: every piece is an existing component; one new composite and one layout stylesheet.
| Piece | Built from | Notes |
|---|---|---|
| `worldRow(w, {lead, tail, meta, selected, flip, cls})` (`components/world_row.js`) | `.list-row`, `.world-icon`, badges | One row for a world in the Worlds tab, the Transfer sheet and Trash > Worlds. `flagBadges(flags)`: red `newer`, amber `older` (opening upgrades it), blue `modded` / `modded_same` / `unknown`, always with text, never color alone. `timeLeft(s)`: "6d 4h left" through Intl units + `t()`. Gallery: Data > World rows |
| Transfer sheet (`components/transfer_sheet.js` + `transfer_view.js`) | `openDialog({shape:'wide'})`, `segmented`, `checkbox`, radio, banners, `progressBar`, `task-line` | Grows from the control that opened it; the first selected world's icon is the shared element (`sharedTransition` from the row). Plan is the backend's, refreshed 150 ms after each change. Rows inside stay solid (no glass inside glass) |
| Selection toolbar, drop shelf (`pages/instance/worlds_tools.js`) | `.row`, buttons, `.chip` + `drop-target` | The shelf only exists while a world is dragged; every drag action is also in the per-world menu (`menuButton` + `contextMenu`, Shift+F10) |
| Trash > Worlds (`pages/trash/worlds.js`, `world_restore.js`) | `tabs()` + `swapPanel`, list rows, `progressBar`, banners | Countdown text swaps (`swapContent`) once a minute; deleted rows leave with `removeItem`, the list re-sorts with `flip`. Delete for good = type the name (`confirmTyped`) |
| `css/worldmove.css` | tokens only | layout, the toolbar strip, the dashed shelf, sheet list heights |
- Decision: the Transfer sheet is the `wide` dialog, not the bottom `sheet` shape. Why: the brief asks for it to open from its trigger; only modal and wide grow from the opener.
- Decision: the checkbox labels in world rows are visually hidden (the row already shows the name) but stay the accessible name ("Select Cozy Hills").
- Decision: world deletes no longer ask "trash or permanent": a world always goes to the world trash with an Undo toast. The one question left is when the world trash would go over its size limit (keep everything, or delete the oldest now). Deleting for good happens only in Trash > Worlds.
- Decision: a transfer task cannot pause (`task.public.pausable = false` hides Pause in the Downloads panel); Cancel removes the unfinished copy.
- Decision (P10a): Horizon instances are ordinary transfer targets and sources (same saves folder and format, tested on a real 26.2 to 26.3 copy). Two Horizon-only marks reuse the flag badges: `horizon_newer` (red, blocks the target, no "transfer anyway": Horizon is pinned to one version) and `horizon_mods` (blue, own banner: Java mods are left behind, not "needed"). A Horizon target row says "Horizon · Minecraft 26.3"; the drop shelf uses the `zap` icon from the Horizon nav item.
- Fixed while building: an `iconButton({tip: true})` is wrapped in its tooltip, so a menu bound to the wrapper could not give focus back. Bind menus to `wrapper.querySelector('button')`.

### Not seen (all phases)
WebView2 and WebKitGTK (glass, `zoom`, `linear()`, View Transitions, `:has()`, container queries, `focusVisible`), a real GPU, real screen readers (only axe and scripted checks), Firefox, HiDPI on a real panel, touch, real audio, real pickers and drag and drop, the drawn title bar and resize grips on a real desktop.

