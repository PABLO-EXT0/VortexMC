# VortexMC design system (M14, motion M15, accessibility M18)

One system, no exceptions: **tokens only, existing components only, every state designed, motion tokens only.**
`tests/test_design.py` enforces the mechanical parts (raw colors, timings, spacing, radius, what animates, contrast, icons, fonts, licenses).
See it live: Settings > About > Design gallery (`#/design`), with a theme switcher and live contrast numbers.

## Files
| File | Holds |
|---|---|
| `css/fonts.css` | Inter variable (latin + latin-ext), vendored in `assets/fonts/`, OFL |
| `css/tokens.css` | type, spacing, radius, accent ramp, neutrals, semantic colors, elevation, layout, glass tokens |
| `css/motion.css` | durations, easings, `--motion-scale`, keyframes, reduced-motion rules |
| `css/themes/*.css` | per-theme color overrides only (dark is the default in tokens.css) |
| `css/base.css` | reset, typography roles, shell, page structure, layout helpers |
| `css/buttons.css` `forms.css` `surfaces.css` `feedback.css` `data.css` | components |
| `css/glass.css` | glass surfaces (M13) |
| `assets/icons.svg` | Lucide sprite built by `tools/build_icons.py` from `tools/icons.txt` |

## Tokens
- Spacing (4px base): `--space-1..7` = 4, 8, 12, 16, 24, 32, 48. No raw px of 4 or more in padding, margin or gap.
- Type: `--fs-xs..3xl` = 12, 13, 14, 16, 20, 28, 40; weights 400, 500, 600; `.t-display .t-title .t-heading .t-subheading .t-body .t-small .t-caption .t-eyebrow`; `.num` for tabular figures.
- Radius: `--radius-sm|md|lg|pill`. `--radius` is the user's corner setting; sm and lg follow it.
- Elevation: `--shadow-1` resting cards, `-2` raised, `-3` popovers and toasts, `-4` dialogs. Themes set only `--shadow-rgb` and `--shadow-k`.
- Color: `--bg --surface --surface-2 --surface-hover --border --border-strong --text --text-dim`; semantic `--danger --success --warning --info` with `-soft` tints and `--on-danger`; accent ramp `--accent-50..900` generated from `--accent`, plus `--accent-soft`, `--accent-text` (accent as text or a thin line) and `--focus-ring`.
- Contrast (tested for every theme and preset): text and semantic colors 4.5:1 on every surface (also on their own 14% tint), `--border-strong` 3:1, accent text for every swatch in Settings 4.5:1. Control edges use `--border-strong`; `--border` is decoration only.
- Motion: `--dur-1..4` = 90, 150, 220, 360 ms, each times `--motion-scale` (0 when reduced). `--ease-standard|out|in|spring`. Only transform and opacity animate. Hover and pressed use a state layer (a `::before` whose opacity goes to `--state-hover` / `--state-press`).

## Components and states
Default, hover, focus-visible, active, disabled, loading and error exist for all of them; the gallery shows each.
- Buttons: `.btn` + `-primary -ghost -danger`, `-sm -lg`, `-icon`, `.btn-group`; loading is `aria-busy="true"`. JS: `button()`, `iconButton()`, `tooltip()` in `components/ui.js`.
- Fields: `.input .textarea .select-wrap > .select`, `.field` with `.field-hint` / `.field-error` (`formField()`), `.check` (checkbox, radio), `.toggle`, `.slider`, `.segmented`, `.tabs` (`controls.js`: `checkbox radioGroup toggle slider segmented select selectBox tabs`).
- Surfaces: `.card` (+ `-hero -flat -raised -interactive`), `.dialog` (`openDialog`, `confirmDialog`), `.popover` + `.menu-item`, `.toast` (`toast.info|success|error`).
- Feedback: `.banner-info|success|warning|danger` (`banner()`), `.badge` (`badge()`), `.chip` (`chip()`), `.progress` (`progressBar()`, `setProgress()`; the fill scales with `--p`), `.skeleton`, `emptyState({iconName})`, `errorState`, `.kbd`.
- Command palette (M12): `.dialog.palette` (`components/palette*.js`, `css/palette.css`): combobox + listbox, `.palette-item` uses the state layer, selection = layer + 2px accent edge. Glass comes from `.dialog`. Shortcuts: `components/shortcuts.js`.
- Data: `.stat`, `.kv`, `.table`, `.list` / `.list-row`, `.log`.
- Page: `.page` (max `--content-max`), `pageHeader({title, subtitle, actions})`, `.section-head`. The icon-only sidebar starts at 1000px; layouts hold down to 900px.
- Glass themes: major layers only (sidebar, top bar, cards, dialogs); popovers, rows and nested cards stay solid.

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
Rules: only `transform` and `opacity` animate (the number tween changes text only); scripted `.animate()` exists only in `motion/flip.js`; no raw durations in script; every looping animation must be listed in the reduced-motion block of `motion.css` (a test checks). Popovers and the account menu still only animate in.
Gallery: `#/design?tab=motion` has each pattern with replay buttons.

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
Fonts: Inter ships with the app (default setting `system` = Inter; `native` = OS UI font). Licenses are in `THIRD_PARTY_LICENSES/`.

## Rules for new pages
Use the classes and builders above, tokens for every value, an icon from the sprite, a skeleton while loading, an `emptyState` and an `errorState` for the empty and failed cases, sentence-case microcopy. Nothing remote. Check the page in the gallery themes at 900, 1100 and 1400px.

## Home hero (M16a)
- Hero context is always dark: `.scene` re-points `--text/--surface/--border` to `--scene-*` tokens, so text works over any picture (scrim keeps ink-dim >= 4.5:1 on a white picture). Accent is scoped with `.accent-scope` + element `--accent`; only transform/opacity animate. Parallax layers sit in `.scene-picwrap` so the launch zoom does not fight them.
- Everything is switched by `heroPrefs()`; Lite sets `--motion-scale` .5 (never overrides reduced motion) and hides hero layers. Splash, ring and hero entry use motion tokens; reduced motion = instant.
- Player figure: halo (`--scene-glow`) behind, contact shadow (`--scene-shade-1`) under the feet, name tag pill with a pencil link to the Skin page. The flat figure is the same picture, never an empty box.
- Per-instance mood: `.mood` (accent wash + top edge) on instance cards and the instance header.

## Known gaps
- The list a native `<select>` opens, the color picker popup and the file chooser are the system's; the closed controls are styled.
- Chromium only was run (headless). Firefox, WebView2 and WebKitGTK are untested. `color-mix()` needs Chromium 111, Firefox 113 or Safari 16.2.
- A custom accent outside the eight swatches is not contrast-checked.
- Existing pages keep their old hand-written markup (same classes); migrate them to the builders as they are touched.
- Inter covers latin and latin-ext; other scripts fall back to the system font.
