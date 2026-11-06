# UI inventory data (generated, do not edit)

Regenerate with `python tools/ui_inventory.py`. The written inventory is docs/UI_INVENTORY.md.

## Totals
- Stylesheets 47, 2916 lines, 230323 bytes.
- JS modules 270 (250 without mocks), 17894 lines.
- Custom properties 183, classes 963, routes 13, components 74.
- Bridge methods 243, strings 2472, icons 66, settings keys 67.

## Routes (frozen: brief rule 1)
| Hash | Id | In nav | Parent | Module |
|---|---|---|---|---|
| `#/` | home | yes |  | `./pages/home.js` |
| `#/instances` | instances | yes |  | `./pages/instances.js` |
| `#/horizon` | horizon | yes |  | `./pages/horizon.js` |
| `#/discover` | discover | yes |  | `./pages/discover.js` |
| `#/accounts` | accounts | yes |  | `./pages/accounts.js` |
| `#/instance` | instance | no | instances | `./pages/instance.js` |
| `#/packs` | packs | no | instances | `./pages/packs.js` |
| `#/horizon-project` | horizon-project | no | discover | `./pages/horizon_project.js` |
| `#/skin` | skin | no | accounts | `./pages/skin.js` |
| `#/design` | design | no | settings | `./pages/design.js` |
| `#/trash` | trash | no | settings | `./pages/trash.js` |
| `#/security` | security | no | settings | `./pages/security.js` |
| `#/settings` | settings | yes |  | `./pages/settings.js` |

## Stylesheets (load order, rebuild phase)
| File | Lines | Bytes | Classes | Phase |
|---|---|---|---|---|
| `fonts.css` | 42 | 3563 | 0 | P1 |
| `tokens.css` | 223 | 11788 | 2 | P1 |
| `motion.css` | 133 | 11501 | 25 | P3 |
| `themes/light.css` | 28 | 838 | 0 | P1 |
| `themes/amoled.css` | 10 | 206 | 0 | P1 |
| `themes/glass-dark.css` | 17 | 482 | 0 | P1 |
| `themes/glass-light.css` | 31 | 1014 | 0 | P1 |
| `themes/high-contrast.css` | 26 | 767 | 0 | P1 |
| `base.css` | 63 | 4322 | 32 | P4 |
| `shell.css` | 131 | 10817 | 40 | ? |
| `splash.css` | 27 | 1882 | 10 | P5 |
| `buttons.css` | 101 | 7249 | 29 | P2 |
| `forms.css` | 196 | 18426 | 51 | P2 |
| `surfaces.css` | 89 | 7994 | 34 | P2 |
| `feedback.css` | 124 | 9726 | 57 | P2 |
| `data.css` | 78 | 6657 | 44 | P2 |
| `menus.css` | 86 | 7249 | 38 | ? |
| `pickers.css` | 60 | 5699 | 21 | ? |
| `glass.css` | 48 | 3631 | 7 | P1 |
| `settings.css` | 88 | 6720 | 43 | P8 |
| `appearance.css` | 54 | 4500 | 30 | ? |
| `game.css` | 25 | 1454 | 13 | P6 |
| `accounts.css` | 86 | 7452 | 58 | P8 |
| `discover.css` | 95 | 8569 | 66 | P7 |
| `downloads.css` | 31 | 2866 | 19 | ? |
| `instances.css` | 56 | 5159 | 28 | ? |
| `instance.css` | 117 | 8961 | 75 | ? |
| `mods.css` | 40 | 3127 | 28 | P6 |
| `packs.css` | 39 | 3290 | 27 | P7 |
| `horizon_native.css` | 71 | 6466 | 46 | P6 |
| `channels.css` | 22 | 1587 | 11 | P6 |
| `modpacks.css` | 7 | 481 | 5 | P7 |
| `import.css` | 26 | 2215 | 14 | P8 |
| `perf.css` | 14 | 895 | 14 | P6 |
| `media.css` | 55 | 4853 | 40 | P6 |
| `palette.css` | 34 | 2730 | 17 | P4 |
| `home.css` | 79 | 6506 | 46 | P5 |
| `wizard.css` | 29 | 2084 | 19 | P5 |
| `notify.css` | 28 | 2620 | 17 | P5 |
| `hero.css` | 112 | 8631 | 38 | P5 |
| `panorama.css` | 39 | 3495 | 26 | ? |
| `hero_launch.css` | 48 | 4580 | 23 | P5 |
| `home_servers.css` | 14 | 1542 | 11 | P5 |
| `feel.css` | 4 | 267 | 3 | P7 |
| `design.css` | 77 | 6996 | 62 | P2 |
| `security.css` | 45 | 3605 | 30 | P8 |
| `alive.css` | 68 | 4861 | 16 | ? |

Not linked from index.html: none.

## Custom properties (uses counted in CSS and non-mock JS)
| Token | Defined in | CSS uses | JS uses |
|---|---|---|---|
| `--accent` | tokens.css | 63 | 7 |
| `--accent-100` | tokens.css | 0 | 0 |
| `--accent-200` | tokens.css | 0 | 0 |
| `--accent-300` | tokens.css | 1 | 0 |
| `--accent-400` | tokens.css | 0 | 0 |
| `--accent-50` | tokens.css | 0 | 0 |
| `--accent-500` | tokens.css | 0 | 0 |
| `--accent-600` | tokens.css | 0 | 0 |
| `--accent-700` | tokens.css | 0 | 0 |
| `--accent-800` | tokens.css | 1 | 0 |
| `--accent-900` | tokens.css | 0 | 0 |
| `--accent-soft` | tokens.css | 18 | 0 |
| `--accent-soft-strong` | tokens.css | 6 | 0 |
| `--accent-text` | tokens.css | 49 | 1 |
| `--accent-text-mix` | glass-light.css, high-contrast.css, light.css, tokens.css | 1 | 0 |
| `--ambient-a` | glass-light.css, light.css, tokens.css | 1 | 2 |
| `--ambient-b` | glass-light.css, light.css, tokens.css | 1 | 4 |
| `--ambient-c` | glass-light.css, light.css, tokens.css | 1 | 4 |
| `--ambient-spot` | glass-light.css, light.css, tokens.css | 0 | 2 |
| `--ambient-strength` | amoled.css, glass-dark.css, glass-light.css, high-contrast.css, light.css, tokens.css | 0 | 1 |
| `--av` | data.css | 6 | 0 |
| `--ax` | motion.css | 2 | 0 |
| `--ay` | motion.css | 2 | 0 |
| `--banner-ink` | feedback.css | 2 | 0 |
| `--bg` | amoled.css, glass-dark.css, glass-light.css, high-contrast.css, light.css, tokens.css | 7 | 2 |
| `--bg-blur` | tokens.css | 2 | 1 |
| `--bg-dim` | tokens.css | 1 | 1 |
| `--border` | amoled.css, glass-dark.css, glass-light.css, hero.css, high-contrast.css, light.css, tokens.css | 69 | 1 |
| `--border-strong` | hero.css, tokens.css | 33 | 2 |
| `--btn-bg` | buttons.css | 1 | 0 |
| `--btn-edge` | buttons.css | 1 | 0 |
| `--btn-ink` | buttons.css | 1 | 0 |
| `--card-pad` | tokens.css | 1 | 0 |
| `--channel-native` | glass-light.css, light.css, tokens.css | 2 | 0 |
| `--channel-nightly` | glass-light.css, light.css, tokens.css | 2 | 0 |
| `--content-max` | tokens.css | 1 | 0 |
| `--control-h` | tokens.css | 22 | 0 |
| `--control-h-lg` | tokens.css | 6 | 0 |
| `--control-h-sm` | tokens.css | 8 | 0 |
| `--control-pad-y` | tokens.css | 1 | 0 |
| `--dlg-oy` | palette.css | 1 | 1 |
| `--drawer-w` | tokens.css | 1 | 0 |
| `--dur-1` | motion.css | 12 | 3 |
| `--dur-2` | motion.css | 62 | 3 |
| `--dur-3` | motion.css | 55 | 3 |
| `--dur-4` | motion.css | 34 | 3 |
| `--ease-emphasized-in` | motion.css | 0 | 0 |
| `--ease-emphasized-out` | motion.css | 6 | 0 |
| `--ease-in` | motion.css | 12 | 2 |
| `--ease-out` | motion.css | 23 | 2 |
| `--ease-spring` | motion.css | 41 | 2 |
| `--ease-standard` | motion.css | 77 | 3 |
| `--editor-w` | tokens.css | 2 | 0 |
| `--enter-dist` | motion.css | 7 | 0 |
| `--enter-dist-lg` | motion.css | 5 | 0 |
| `--fill` | forms.css | 2 | 1 |
| `--focus` | high-contrast.css, tokens.css | 29 | 0 |
| `--focus-width` | high-contrast.css, tokens.css | 33 | 0 |
| `--font-display` | tokens.css | 6 | 0 |
| `--font-mono` | tokens.css | 10 | 0 |
| `--font-sans` | tokens.css | 3 | 0 |
| `--fs-2xl` | tokens.css | 3 | 0 |
| `--fs-3xl` | tokens.css | 1 | 0 |
| `--fs-lg` | tokens.css | 7 | 0 |
| `--fs-md` | tokens.css | 7 | 0 |
| `--fs-sm` | tokens.css | 77 | 0 |
| `--fs-xl` | tokens.css | 8 | 0 |
| `--fs-xs` | tokens.css | 78 | 0 |
| `--fw-medium` | tokens.css | 21 | 0 |
| `--fw-regular` | tokens.css | 2 | 0 |
| `--fw-semibold` | tokens.css | 45 | 0 |
| `--glare` | glass-light.css, light.css, tokens.css | 1 | 0 |
| `--glass-a` | tokens.css | 1 | 2 |
| `--glass-a-hi` | glass.css, tokens.css | 2 | 0 |
| `--glass-a-lo` | glass.css, tokens.css | 1 | 0 |
| `--glass-bg` | tokens.css | 1 | 0 |
| `--glass-blur` | glass.css, tokens.css | 2 | 2 |
| `--glass-border` | glass-dark.css, glass-light.css, glass.css, tokens.css | 1 | 0 |
| `--glass-grain` | tokens.css | 1 | 0 |
| `--glass-grain-size` | tokens.css | 1 | 0 |
| `--glass-highlight` | glass-dark.css, glass-light.css, glass.css, tokens.css | 3 | 0 |
| `--glass-i` | tokens.css | 4 | 1 |
| `--glass-sat` | tokens.css | 2 | 2 |
| `--grip-w` | tokens.css | 6 | 0 |
| `--icon-px` | buttons.css, data.css, forms.css, shell.css | 3 | 0 |
| `--lh-base` | tokens.css | 4 | 0 |
| `--lh-tight` | tokens.css | 8 | 0 |
| `--magnet-max` | motion.css | 0 | 1 |
| `--motion-scale` | motion.css | 5 | 0 |
| `--nav-icon-inset` | tokens.css | 3 | 0 |
| `--nav-pad-y` | tokens.css | 1 | 0 |
| `--nav-slit` | tokens.css | 1 | 0 |
| `--on-accent` | tokens.css | 11 | 3 |
| `--on-danger` | glass-light.css, high-contrast.css, light.css, tokens.css | 2 | 0 |
| `--overlay` | glass-dark.css, glass-light.css, high-contrast.css, light.css, tokens.css | 2 | 0 |
| `--overlay-blur` | tokens.css | 2 | 0 |
| `--page-pad` | tokens.css | 4 | 0 |
| `--pano-firefly` | tokens.css | 0 | 1 |
| `--pano-land` | tokens.css | 0 | 0 |
| `--pano-lit` | tokens.css | 0 | 0 |
| `--pano-sky-low` | tokens.css | 0 | 0 |
| `--pano-sky-top` | tokens.css | 0 | 0 |
| `--pano-star` | tokens.css | 0 | 0 |
| `--pano-stars` | tokens.css | 0 | 1 |
| `--pano-sun` | tokens.css | 0 | 0 |
| `--pano-z` | panorama.css | 1 | 2 |
| `--particle-dust` | high-contrast.css, tokens.css | 0 | 2 |
| `--particle-ember` | high-contrast.css, tokens.css | 0 | 2 |
| `--particle-snow` | high-contrast.css, tokens.css | 0 | 2 |
| `--radius` | tokens.css | 25 | 1 |
| `--radius-lg` | tokens.css | 20 | 0 |
| `--radius-md` | tokens.css | 7 | 0 |
| `--radius-pill` | tokens.css | 33 | 0 |
| `--radius-sm` | tokens.css | 76 | 0 |
| `--rail-pad` | tokens.css | 2 | 0 |
| `--rail-w-compact` | tokens.css | 2 | 0 |
| `--ring-size` | feedback.css | 2 | 0 |
| `--scale-floor` | motion.css | 0 | 0 |
| `--scene-base` | tokens.css | 11 | 0 |
| `--scene-border` | tokens.css | 9 | 0 |
| `--scene-glow` | tokens.css | 1 | 0 |
| `--scene-ink` | tokens.css | 3 | 2 |
| `--scene-ink-dim` | tokens.css | 9 | 0 |
| `--scene-pic-bright` | tokens.css | 2 | 0 |
| `--scene-shade-1` | tokens.css | 4 | 0 |
| `--scene-shade-2` | tokens.css | 1 | 0 |
| `--scene-shade-3` | tokens.css | 0 | 0 |
| `--scene-surface` | tokens.css | 4 | 0 |
| `--scene-surface-hover` | tokens.css | 2 | 0 |
| `--scene-surface-solid` | tokens.css | 4 | 0 |
| `--search-w` | tokens.css | 1 | 0 |
| `--shadow-1` | tokens.css | 14 | 0 |
| `--shadow-2` | tokens.css | 3 | 0 |
| `--shadow-3` | tokens.css | 5 | 0 |
| `--shadow-4` | tokens.css | 3 | 0 |
| `--shadow-a` | tokens.css | 8 | 0 |
| `--shadow-k` | amoled.css, glass-dark.css, glass-light.css, high-contrast.css, light.css, tokens.css | 1 | 0 |
| `--shadow-rgb` | glass-light.css, light.css, tokens.css | 8 | 2 |
| `--shadow-user` | tokens.css | 1 | 2 |
| `--sheen-light` | tokens.css | 1 | 0 |
| `--sheen-size` | tokens.css | 4 | 0 |
| `--sidebar-w` | shell.css, tokens.css | 1 | 0 |
| `--sidebar-w-full` | tokens.css | 1 | 1 |
| `--space-1` | tokens.css | 146 | 1 |
| `--space-2` | tokens.css | 213 | 0 |
| `--space-3` | tokens.css | 217 | 0 |
| `--space-4` | tokens.css | 96 | 0 |
| `--space-5` | tokens.css | 65 | 0 |
| `--space-6` | tokens.css | 30 | 0 |
| `--space-7` | tokens.css | 74 | 0 |
| `--stack-gap` | tokens.css | 15 | 0 |
| `--stagger` | motion.css | 4 | 1 |
| `--state-hover` | tokens.css | 18 | 0 |
| `--state-press` | tokens.css | 8 | 0 |
| `--status-danger` | glass-light.css, high-contrast.css, light.css, tokens.css | 44 | 1 |
| `--status-danger-soft` | tokens.css | 12 | 0 |
| `--status-info` | glass-light.css, high-contrast.css, light.css, tokens.css | 7 | 1 |
| `--status-info-soft` | tokens.css | 3 | 0 |
| `--status-success` | glass-light.css, high-contrast.css, light.css, tokens.css | 29 | 1 |
| `--status-success-soft` | tokens.css | 9 | 0 |
| `--status-warning` | glass-light.css, high-contrast.css, light.css, tokens.css | 22 | 2 |
| `--status-warning-soft` | tokens.css | 9 | 0 |
| `--surface-1` | amoled.css, glass-dark.css, glass-light.css, hero.css, high-contrast.css, light.css, tokens.css | 33 | 2 |
| `--surface-2` | amoled.css, glass-dark.css, glass-light.css, hero.css, high-contrast.css, light.css, tokens.css | 46 | 2 |
| `--surface-3` | amoled.css, glass-dark.css, glass-light.css, hero.css, high-contrast.css, light.css, tokens.css | 14 | 1 |
| `--surface-solid` | hero.css, tokens.css | 11 | 0 |
| `--target-min` | tokens.css | 12 | 0 |
| `--text-1` | glass-dark.css, glass-light.css, hero.css, high-contrast.css, light.css, tokens.css | 79 | 1 |
| `--text-2` | glass-dark.css, glass-light.css, hero.css, high-contrast.css, light.css, tokens.css | 87 | 1 |
| `--text-3` | glass-dark.css, glass-light.css, hero.css, high-contrast.css, light.css, tokens.css | 29 | 1 |
| `--tilt-depth` | motion.css | 0 | 1 |
| `--tilt-max` | motion.css | 0 | 1 |
| `--tip-delay` | tokens.css | 1 | 1 |
| `--tip-from` | feedback.css | 1 | 0 |
| `--tip-wait` | feedback.css | 1 | 0 |
| `--titlebar-h` | tokens.css | 3 | 0 |
| `--toast-w` | tokens.css | 1 | 0 |
| `--topbar-h` | tokens.css | 2 | 0 |
| `--ui-scale` | tokens.css | 3 | 1 |
| `--window-btn-w` | tokens.css | 1 | 0 |
| `--z-popover` | tokens.css | 3 | 0 |
| `--z-toast` | tokens.css | 7 | 0 |
| `--z-topbar` | tokens.css | 3 | 0 |

Used in CSS with no CSS definition (set from JS or inline): `--bg-image`, `--chip`, `--d`, `--dlg-ox`, `--f`, `--gx-track-w`, `--h`, `--hue-color`, `--i`, `--menu-ox`, `--menu-oy`, `--p`, `--pano-blur`, `--pano-dim`, `--pano-sat`, `--pano-scrim`, `--pano-tint`, `--pano-vignette`, `--pick`, `--s`, `--shot-columns`, `--tip-shift`, `--toast-ms`, `--x`, `--y`.

## Tokens redefined below :root (aliases must be re-declared on these scopes)
| Selector | Tokens |
|---|---|
| `.avatar` | --av |
| `.avatar-24` | --av |
| `.avatar-32` | --av |
| `.avatar-56` | --av |
| `.banner-danger` | --banner-ink |
| `.banner-info` | --banner-ink |
| `.banner-offline` | --banner-ink |
| `.banner-success` | --banner-ink |
| `.banner-warning` | --banner-ink |
| `.btn` | --btn-bg --btn-edge --btn-ink |
| `.btn-danger` | --btn-bg --btn-edge --btn-ink |
| `.btn-danger-quiet` | --btn-bg --btn-edge --btn-ink |
| `.btn-ghost` | --btn-bg --btn-edge |
| `.btn-primary` | --btn-bg --btn-edge --btn-ink |
| `.btn-toggle[aria-pressed="true"]` | --btn-bg --btn-edge --btn-ink |
| `.btn[data-state="success"]:not(.btn-primary)` | --btn-ink |
| `.check-box .icon` | --icon-px |
| `.dialog.palette` | --dlg-oy |
| `.icon` | --icon-px |
| `.icon-16` | --icon-px |
| `.icon-20` | --icon-px |
| `.icon-24` | --icon-px |
| `.input-box > .icon` | --icon-px |
| `.nav-item .icon` | --icon-px |
| `.pano-cube` | --pano-z |
| `.ring-lg` | --ring-size |
| `.ring-sm` | --ring-size |
| `.scene` | --border --border-strong --surface-1 --surface-2 --surface-3 --surface-solid --text-1 --text-2 --text-3 |
| `.scene, .scene[data-time="dusk"]` | --pano-land --pano-lit --pano-sky-low --pano-sky-top --pano-star --pano-stars --pano-sun |
| `.scene[data-time="dawn"]` | --pano-land --pano-lit --pano-sky-low --pano-sky-top --pano-star --pano-stars --pano-sun |
| `.scene[data-time="day"]` | --pano-land --pano-lit --pano-sky-low --pano-sky-top --pano-star --pano-stars --pano-sun |
| `.scene[data-time="night"]` | --pano-land --pano-lit --pano-sky-low --pano-sky-top --pano-star --pano-stars --pano-sun |
| `.select-wrap > .icon` | --icon-px |
| `.slider` | --fill |
| `.table th[aria-sort] .icon` | --icon-px |
| `.tip-text` | --tip-wait |
| `.tip-text.is-below` | --tip-from |
| `.tip-text.is-warm` | --tip-wait |
| `.tip-text:not(.is-below)` | --tip-from |
| `.view` | --ax --ay |
| `.view[data-axis="back"]` | --ax --ay |
| `.view[data-axis="forward"]` | --ax --ay |
| `.view[data-axis="next"]` | --ay |
| `.view[data-axis="prev"]` | --ay |
| `:is(.field-error, .field-ok) .icon` | --icon-px |
| `:root, .accent-scope` | --accent-100 --accent-200 --accent-300 --accent-400 --accent-50 --accent-500 --accent-600 --accent-700 --accent-800 --accent-900 --accent-soft --accent-soft-strong --accent-text |
| `:where(.btn, .menu-item, .toast, .badge, .chip, .tab, .segment) .icon` | --icon-px |
| `:where(.btn-lg) .icon` | --icon-px |
| `html[data-nav="top"] .view[data-axis="next"]` | --ax --ay |
| `html[data-nav="top"] .view[data-axis="prev"]` | --ax --ay |
| `html[data-transparency="reduced"], html[data-lite="on"]` | --overlay-blur |

## Classes per stylesheet (`name*` = no string in JS or index.html names it: may be dynamic or dead)
- `tokens.css`: accent-scope scene
- `motion.css`: badge-live btn indeterminate is-back is-entering is-forward is-indeterminate is-leaving is-swapped is-swapped-self live-glow login-spin nudge page-enter page-ghost page-leave page-sk progress ring skeleton sky-light splash-ring theme-veil toast view
- `base.css`: badge between check-box chip dim grid kv link num page page-head page-head-actions page-head-text progress row section-head section-title skip-link spacer sr-only stack stack-lg t-body t-caption t-display t-eyebrow t-heading t-small t-subheading t-title tight toggle-track
- `shell.css`: app brand brand-mark brand-name card crumb crumb-link grip-e* grip-s* grip-se* icon is-scrolled is-still kbd main nav nav-glide nav-item nav-label page-title rail-foot rail-inner rail-tip rail-toggle search-pill search-pill-text sidebar sidebar-foot titlebar titlebar-controls titlebar-drag titlebar-icon titlebar-name topbar topbar-lead topbar-tools view window-btn window-close window-grip
- `splash.css`: app brand-mark is-gone is-leaving splash splash-core splash-mark splash-name splash-ring splash-status
- `buttons.css`: badge btn btn-danger btn-danger-quiet btn-done btn-fill btn-ghost btn-group btn-icon btn-lg btn-play btn-primary btn-secondary* btn-sm btn-split btn-split-more btn-toggle chip icon icon-16* icon-20* icon-24* is-active is-focus is-hover menu-item segment tab toast
- `forms.css`: btn check check-box check-hint check-text field field-error field-hint field-label field-ok float has-action has-glide has-icon hex icon input input-action input-box is-active is-back is-focus is-fwd is-hover is-invalid is-placeholder is-still panel-in seg-glide segment segmented select select-face-text select-native select-wrap short slider slider-box slider-bubble slider-row slider-value stepper stepper-unit tab tab-count tabs tabs-ink textarea toggle toggle-track wide
- `surfaces.css`: btn card card-flat card-head card-hero card-inset card-interactive dialog dialog-actions dialog-body dialog-drawer dialog-head dialog-sheet dialog-sk dialog-wide error field input is-active is-closing is-dragging is-focus is-hover is-selected select select-wrap success toast toast-body toast-count toast-icon toast-life toasts warning
- `feedback.css`: badge badge-accent badge-bad badge-count badge-dot badge-info* badge-live badge-ok badge-warn banner banner-actions banner-body banner-danger* banner-info* banner-offline* banner-success* banner-title banner-warning* btn-icon card chip chip-removable danger empty empty-flat empty-icon error icon indeterminate is-below is-done is-error is-hover is-indeterminate is-paused is-shown is-warm kbd muted notice progress progress-meta progress-sm* ring ring-arc ring-label ring-lg* ring-sm* ring-track short sk-card sk-circle sk-line sk-title skeleton tip tip-text
- `data.css`: avatar avatar-24* avatar-32* avatar-56* avatar-dot avatar-face icon is-busy is-disabled is-down is-error is-hover is-ring is-selected is-still is-up kv label list list-lead list-main list-row log num odo odo-char odo-digit player-head player-head-box player-head-tile sk-line skeleton stat stat-delta stat-name stat-tile stat-tiles stat-top stat-value table value vlist vlist-gap vlist-rows
- `menus.css`: combobox danger icon input input-box is-active is-closing is-current is-danger is-floating is-hover is-keyboard is-on is-opening is-staggered is-still listbox listbox-button listbox-main listbox-meta listbox-title menu menu-empty menu-glide menu-group menu-item menu-item-hint menu-item-label menu-item-mark menu-item-meta menu-item-more menu-item-text menu-scroll menu-search menu-sep popover popover-panel popover-title
- `pickers.css`: color-picker color-swatch-btn cp-chip cp-field cp-hue cp-preview cp-recent cp-recent-empty cp-row cp-thumb dropzone dropzone-hint dropzone-icon dropzone-title input is-busy is-done is-dragging is-error is-over is-reject
- `glass.css`: card content-card dialog glass glass-sheen sidebar topbar
- `settings.css`: bg-thumb drop-target is-found is-hidden list-main mini-main mini-side row saved-path set-head set-hit set-hits set-main set-nav set-nav-group set-nav-icon set-nav-item set-nav-title set-page set-panel set-path set-results set-side set-view set-wrap setting setting-control setting-hint setting-label settings-body slider-row swatch swatches tab-grip tab-icon tab-label tab-list tab-row theme-card theme-grid theme-mini theme-name tint-controls
- `appearance.css`: drop-target glass-sheen has-sheen icon input is-changed is-failing is-on list-main look-thumb main preset-chip preset-chip-name preset-list preset-menu preset-name preset-note preset-row segmented te-body te-field te-foot te-group te-guard te-head te-label te-name te-tight theme-editor tint-controls
- `game.css`: account-row console console-follow console-line java-path java-row kv-wide lv-debug* lv-error* lv-fatal* lv-trace* lv-warn* stack
- `accounts.css`: account-chip account-menu account-row acct-acts acct-add acct-aside acct-dev acct-face acct-list acct-marks acct-ms acct-name acct-note acct-others acct-page acct-plate acct-row-acts acct-split acct-who avatar-96* avatar-face cape-grid cape-none cape-thumb cape-tile card gx-fails gx-login hz-panel icon input-box is-drop is-quiet is-short is-warn list-main login-acts login-center login-code login-done login-spin login-steps login-timer login-view plain player-head player-head-box player-head-tile ring sec-panel skin-layout skin-preview skin-preview-gl skin-stage sv-box sv-face sv-rig sv-stage
- `discover.css`: content-actions content-age content-card content-grid content-icon content-install content-installed content-main content-meta content-name content-summary content-tags content-title content-top dim disc disc-active disc-body disc-context disc-context-end disc-count disc-filter-toggle disc-filters disc-hint disc-notices disc-results disc-switch disc-target disc-target-art disc-target-eyebrow disc-target-host disc-target-name disc-target-note disc-target-sub disc-target-text disc-top discover-more empty field glyph hz-filters input input-box is-incompatible is-open is-stale list-main plan-icon plan-list problem-list segmented select-wrap sk-content sky sky-near tab-count version-drawer version-list version-main version-note version-project version-row version-rows version-side version-summary vlist-rows
- `downloads.css`: downloads-stopped empty ring task-acts task-body task-error task-group-acts task-head task-item task-line task-list task-mark task-name task-pill task-pill-icon task-pop task-rate task-step task-title
- `instances.css`: btn-play gx-skies input-box inst-chip inst-empty-acts inst-filters inst-foot inst-grid inst-head inst-meta inst-more inst-progress inst-sky inst-state inst-tools inst-tools-end inst-top instance-card instance-link instance-sub is-hover live-glow segment sky sky-far sky-light sky-near sr-only
- `instance.css`: backup-row backups btn btn-play channel-card console console-line console-tools dim empty fail-panel input input-box inst-aside inst-console inst-danger inst-details inst-health inst-health-mark inst-health-text inst-loader inst-main inst-name inst-now inst-packs inst-panel inst-plate inst-plate-acts inst-plate-state inst-plate-sub inst-plate-text inst-settings inst-sheet inst-sky inst-split inst-tabs inst-tile inst-tiles inst-title is-alert is-short kv-wide list-main list-row listbox-button lv-error* lv-fatal* lv-warn* repair-card row row-acts run-panel run-time select-wrap setting sheet sheet-control sheet-label sheet-row shot-skeleton sk-row sk-row-line sk-row-mark sk-row-text sk-rows skeleton srv-row step step-dot stepper steps tab-count wide world-row worlds-split
- `mods.css`: btn-play dim finding-body finding-meta finding-mods health-badge health-list input-box is-off issues-empty list-main list-row mod-actions mod-badges mod-row mod-sub mod-verified mods-card mods-head mods-last mods-list mods-progress mods-tools pack-row plan-icon repair-row sev-dot vlist
- `packs.css`: banner btn drop-target field icon is-active is-drop list-main mod-badges mod-sub native-drop-hint pack-card pack-col pack-desc pack-hint pack-list pack-rank pack-row pack-save pack-section pack-shaders pack-split pack-thumb packs packs-back shader-now tab-grip
- `horizon_native.css`: dim hconfig-text hproject hproject-head hproject-shots hproject-split hproject-version hupdate hz-dot hz-foot hz-gate hz-limits hz-panel hz-plate hz-plate-acts hz-plate-text hz-track input is-done is-drop is-now is-on list list-main md native-drop-hint native-error native-groups native-hash native-hit native-icon native-log native-log-box native-mods native-panel native-row native-section server-ping srv-cmd srv-host-head srv-signal trust-hash trust-head trust-list trust-row trust-source
- `channels.css`: badge badge-native* badge-nightly* channel-card channel-head channel-update choice choice-body choice-text choice-title choices
- `modpacks.css`: kv modpack-card mono pack-list pack-review
- `import.css`: import-cat import-done import-dot import-foot import-list import-path import-result import-row import-row-text import-sky import-track import-wizard is-done is-now
- `perf.css`: check-text dim fast-box fast-list fast-off fast-version list-main list-row perf-card perf-head perf-note perf-opt perf-opt-title perf-row
- `media.css`: card-head check-text input is-closing is-picked is-zoomed lb-swap lightbox lightbox-bar lightbox-count lightbox-frame lightbox-img lightbox-name lightbox-stage lightbox-title list-main md mini-empty servers-card shot shot-check shot-day shot-gallery shot-row shot-rows shot-select shot-tile shot-tools shots-card srv-addr srv-line srv-motd srv-row srv-sk vlist-rows world-icon world-icon-none world-meta world-row worlds-card
- `palette.css`: dialog icon integration-state kbd menu-glide palette palette-bar palette-empty palette-foot palette-group palette-hint palette-input palette-item palette-label palette-list palette-sk update-notes
- `home.css`: account-add account-head account-more account-row banner banner-actions banner-body btn-play card dim empty empty-icon folder-icon folder-path folder-row folder-text home-account home-empty home-grid home-hero-name home-log home-log-date home-main home-now home-row home-row-acts home-row-name home-row-tail home-row-text home-rows home-side home-tip home-under icon page plain-list progress sev-dot stat-grid status-icon status-list status-name status-row status-task status-text tnum
- `wizard.css`: choice choice-card choice-grid dim hex icon input is-now is-past row wizard wizard-body wizard-done wizard-dots wizard-extra wizard-foot wizard-point wizard-points wizard-step
- `notify.css`: bell bell-count bell-pop empty-flat is-unread notify-actions notify-body notify-dot notify-group notify-icon notify-item notify-list notify-meta notify-pop notify-side notify-text notify-title
- `hero.css`: app gl-copy gl-src gl-wrap icon is-behind is-in quick-add quick-mark quick-name quick-row quick-tile scene scene-body scene-clip scene-cutout scene-dim scene-figure scene-first scene-flat scene-flat-host scene-gl scene-gl-host scene-ground scene-head scene-launch scene-meta scene-name scene-particles scene-shade scene-stage scene-tag scene-tag-edit scene-tag-name scene-tint scene-title scene-vignette scene-zoom
- `panorama.css`: gx-pano gx-pano-box gx-pano-row is-in pano pano-box pano-cube pano-face pano-face-0* pano-face-1* pano-face-2* pano-face-3* pano-face-4* pano-face-5* pano-grid pano-layer pano-pick pano-sky pano-still pano-strip pano-tile pano-tile-name pano-wide scene-sample skin-source-flat skin-source-preview
- `hero_launch.css`: btn-play fail-icon fail-panel fail-text launch launch-fill launch-menu launch-meter launch-morph launch-pick launch-pick-name launch-pick-sub launch-pick-text launch-pick-title launch-step menu-scroll run-dot run-panel run-time scene-status step step-dot steps
- `home_servers.css`: server-actions server-card server-count server-grid server-head server-icon server-letter server-motd server-name server-ping server-text
- `feel.css`: list-main trash-path trash-row
- `design.css`: card empty gx-alive-row gx-block gx-caption gx-card gx-chip gx-context gx-cp gx-curve gx-dot gx-elev gx-empties gx-form gx-glyphs gx-grid gx-grow gx-head gx-icon gx-icons gx-item gx-kb gx-keys gx-lane gx-list gx-look gx-menu-static gx-menus gx-pickers gx-pop gx-radius gx-ramp gx-ramp-step gx-reveal gx-run gx-shared gx-shared-panel gx-shared-tile gx-skeletons gx-slot gx-space gx-stage gx-state gx-state-stage gx-states gx-swatch gx-tab-panel gx-tight gx-tilt gx-titlebar gx-toast gx-toasts gx-toolbar gx-track gx-type icon input is-moved menu-item menu-item-mark progress select-wrap
- `security.css`: audit-list audit-tools audit-when backup-date backup-days badge input-box list-main mod-badges risk-value sec-bad* sec-icon sec-item sec-list sec-ok* sec-panel sec-preview sec-privacy sec-seal sec-tool sec-verdict sec-verdict-text sec-warn* trash-chips trash-meter trash-none trash-path trash-row trash-title trash-tools
- `alive.css`: ambient app btn btn-sheen icon is-current is-hover is-on is-revealed is-tilting live-glow mi-pop mi-settle mi-turn reveal-armed tilt-glare

## Components
| Module | Lines | Imported by | Exports |
|---|---|---|---|
| `js/components/accountmenu.js` | 32 | 1 | initAccountMenu |
| `js/components/avatar.js` | 27 | 5 | avatar |
| `js/components/channel.js` | 6 | 3 | channelName channelBadge |
| `js/components/colorpicker.js` | 111 | 3 | hexToHsv hsvToHex recentColors colorPicker colorField |
| `js/components/contentcard.js` | 48 | 8 | SOURCE_LABEL compactNumber projectIcon projectMeta contentCard |
| `js/components/controls.js` | 167 | 59 | field formField segmented toggle checkbox radioGroup slider selectBox select choiceCards swapPanel tabs |
| `js/components/datafolder.js` | 54 | 2 | dataFolderPanel |
| `js/components/dialog.js` | 73 | 42 | trapTab originFrom openDialog confirmDialog |
| `js/components/dom.js` | 23 | 170 | h |
| `js/components/downloads.js` | 65 | 1 | downloadsPanel |
| `js/components/dropzone.js` | 53 | 4 | dropzone |
| `js/components/external.js` | 17 | 7 | openPage |
| `js/components/fastlist.js` | 19 | 2 | fastList |
| `js/components/float.js` | 68 | 2 | place pushLayer topLayer isLayerOpen |
| `js/components/format.js` | 55 | 42 | formatNumber formatCompact formatPercent formatDate formatTime formatBytes formatMemory formatWhen timeAgo |
| `js/components/glide.js` | 38 | 2 | glide |
| `js/components/glyph.js` | 34 | 2 | glyphCells glyph |
| `js/components/health.js` | 111 | 9 | SEV EVIDENCE worst initHealth loadSummaries healthBadge launchAnywayDialog runFix |
| `js/components/horizon.js` | 16 | 5 | horizonLimits |
| `js/components/icons.js` | 16 | 97 | icon |
| `js/components/inputs.js` | 75 | 8 | textInput numberStepper |
| `js/components/instance_status.js` | 45 | 3 | statusOf instanceStatus runningFor statusBadge statusChip |
| `js/components/lazy.js` | 8 | 7 | whenVisible |
| `js/components/lightbox.js` | 103 | 2 | clampZoom openLightbox emptyNote |
| `js/components/listbox.js` | 44 | 2 | listbox |
| `js/components/live.js` | 8 | 6 | announce |
| `js/components/loaderpicker.js` | 40 | 7 | LOADER_OPTIONS loaderName drawBuilds |
| `js/components/login.js` | 98 | 4 | signIn |
| `js/components/login_views.js` | 82 | 3 | FAILURE_KINDS NO_RETRY codeTimer loginView |
| `js/components/markdown.js` | 60 | 2 | inlinePieces blocks markdown |
| `js/components/menu.js` | 229 | 16 | openMenu menuButton contextMenu openPopover panelButton chevron |
| `js/components/menu_items.js` | 73 | 1 | uid isAction roleOf renderItem filterItems typeahead |
| `js/components/name_dialog.js` | 30 | 2 | askName |
| `js/components/notify.js` | 69 | 1 | initNotifications |
| `js/components/notify_item.js` | 32 | 1 | ACTIONS notifyRow |
| `js/components/packreview.js` | 96 | 3 | reviewForm reviewDialog |
| `js/components/palette.js` | 121 | 0 | openPalette |
| `js/components/palette_items.js` | 61 | 1 | pageItems instanceItems presetItems actionItems |
| `js/components/palette_match.js` | 37 | 1 | score rank |
| `js/components/play.js` | 90 | 27 | gameState isActive STATE_LABEL instanceLabel initGames launch playButton |
| `js/components/presetchip.js` | 42 | 2 | lookThumb initPresetChip |
| `js/components/rail.js` | 47 | 3 | setRailCompact initRailToggle |
| `js/components/removal.js` | 68 | 3 | removeInstance removeWorld |
| `js/components/risk.js` | 21 | 1 | confirmRisks |
| `js/components/safemode.js` | 20 | 3 | startSafeMode |
| `js/components/select.js` | 72 | 1 | enhanceSelect |
| `js/components/server_signal.js` | 11 | 3 | signalLevel serverSignal |
| `js/components/shortcuts.js` | 45 | 2 | showShortcuts initShortcuts |
| `js/components/sidebar.js` | 61 | 1 | createNav |
| `js/components/skinhead.js` | 33 | 5 | loadImage playerHead |
| `js/components/skinviewer.js` | 82 | 2 | skinViewer |
| `js/components/skyline.js` | 62 | 8 | hash randomFrom skylineShape skyline |
| `js/components/stat.js` | 53 | 3 | odometer setOdometer statTile |
| `js/components/states.js` | 51 | 40 | skeleton emptyState noticeCard noBackendState errorState inlineError skeletonRows notFoundState |
| `js/components/task_row.js` | 70 | 2 | splitMessage makeRow updateRow |
| `js/components/tasks.js` | 97 | 1 | initTasks |
| `js/components/theme_editor.js` | 131 | 0 | openThemeEditor |
| `js/components/theme_editor_fields.js` | 13 | 3 | auditMessage labelled group |
| `js/components/titlebar.js` | 63 | 1 | initTitlebar |
| `js/components/toast.js` | 124 | 79 | toast undoLast |
| `js/components/tooltip.js` | 54 | 1 | tooltip |
| `js/components/topbar.js` | 25 | 1 | createTopbar |
| `js/components/ui.js` | 154 | 100 | button iconButton toggleButton splitButton setButtonState banner badge chip pageHeader progressBar progressRing setProgress skeletonLines |
| `js/components/updates.js` | 13 | 2 | initUpdates |
| `js/components/vlist.js` | 131 | 6 | windowFor virtualList |
| `js/components/waittask.js` | 13 | 20 | waitTask |
| `js/components/wizard/done.js` | 27 | 1 | doneStep |
| `js/components/wizard/folder.js` | 19 | 1 | folderStep |
| `js/components/wizard/importstep.js` | 31 | 1 | importStep |
| `js/components/wizard/index.js` | 103 | 6 | openWizard |
| `js/components/wizard/instance.js` | 86 | 1 | instanceStep |
| `js/components/wizard/look.js` | 20 | 4 | lookStep |
| `js/components/wizard/profile.js` | 44 | 1 | profileStep |
| `js/components/wizard/welcome.js` | 18 | 1 | welcomeStep |

## Pages and page parts
| Module | Lines |
|---|---|
| `js/pages/accounts/dev.js` | 23 |
| `js/pages/accounts/microsoft.js` | 27 |
| `js/pages/accounts/rows.js` | 44 |
| `js/pages/accounts.js` | 73 |
| `js/pages/design/accounts.js` | 28 |
| `js/pages/design/alive.js` | 83 |
| `js/pages/design/alive_more.js` | 50 |
| `js/pages/design/choices.js` | 75 |
| `js/pages/design/content.js` | 44 |
| `js/pages/design/contrast.js` | 29 |
| `js/pages/design/controls.js` | 67 |
| `js/pages/design/data.js` | 76 |
| `js/pages/design/feedback.js` | 63 |
| `js/pages/design/fields.js` | 67 |
| `js/pages/design/foundations.js` | 82 |
| `js/pages/design/home.js` | 38 |
| `js/pages/design/instances.js` | 37 |
| `js/pages/design/kit.js` | 20 |
| `js/pages/design/menus.js` | 82 |
| `js/pages/design/motion.js` | 86 |
| `js/pages/design/overlays.js` | 73 |
| `js/pages/design/shell.js` | 34 |
| `js/pages/design/system.js` | 23 |
| `js/pages/design.js` | 51 |
| `js/pages/discover/filters.js` | 50 |
| `js/pages/discover/horizon.js` | 121 |
| `js/pages/discover/install.js` | 82 |
| `js/pages/discover/results.js` | 83 |
| `js/pages/discover/target.js` | 37 |
| `js/pages/discover/versions.js` | 79 |
| `js/pages/discover.js` | 195 |
| `js/pages/home/horizon.js` | 46 |
| `js/pages/home/info.js` | 35 |
| `js/pages/home/launch.js` | 76 |
| `js/pages/home/plain.js` | 29 |
| `js/pages/home/quick.js` | 26 |
| `js/pages/home/quickplay.js` | 11 |
| `js/pages/home/scene.js` | 162 |
| `js/pages/home/scene_data.js` | 34 |
| `js/pages/home/servers.js` | 81 |
| `js/pages/home/side.js` | 108 |
| `js/pages/home/status.js` | 61 |
| `js/pages/home/status_panel.js` | 81 |
| `js/pages/home/update.js` | 16 |
| `js/pages/home.js` | 58 |
| `js/pages/horizon/gate.js` | 23 |
| `js/pages/horizon/server.js` | 69 |
| `js/pages/horizon.js` | 98 |
| `js/pages/horizon_project.js` | 57 |
| `js/pages/instance/backups.js` | 41 |
| `js/pages/instance/console.js` | 80 |
| `js/pages/instance/content.js` | 35 |
| `js/pages/instance/export.js` | 68 |
| `js/pages/instance/fastmods.js` | 51 |
| `js/pages/instance/header.js` | 61 |
| `js/pages/instance/horizon.js` | 63 |
| `js/pages/instance/horizon_config.js` | 39 |
| `js/pages/instance/horizon_convert.js` | 20 |
| `js/pages/instance/horizon_mods.js` | 112 |
| `js/pages/instance/horizon_pack.js` | 51 |
| `js/pages/instance/horizon_prepare.js` | 120 |
| `js/pages/instance/horizon_row.js` | 58 |
| `js/pages/instance/horizon_sets.js` | 48 |
| `js/pages/instance/horizon_trust.js` | 58 |
| `js/pages/instance/horizon_updates.js` | 49 |
| `js/pages/instance/issues.js` | 98 |
| `js/pages/instance/loader.js` | 72 |
| `js/pages/instance/modpack.js` | 78 |
| `js/pages/instance/mods.js` | 154 |
| `js/pages/instance/mods_row.js` | 60 |
| `js/pages/instance/overview.js` | 74 |
| `js/pages/instance/performance.js` | 74 |
| `js/pages/instance/repair.js` | 95 |
| `js/pages/instance/screenshots.js` | 135 |
| `js/pages/instance/servers.js` | 98 |
| `js/pages/instance/settings.js` | 66 |
| `js/pages/instance/shots_data.js` | 40 |
| `js/pages/instance/shots_thumbs.js` | 51 |
| `js/pages/instance/views.js` | 51 |
| `js/pages/instance/worlds.js` | 82 |
| `js/pages/instance.js` | 68 |
| `js/pages/instances/card.js` | 97 |
| `js/pages/instances/fast.js` | 47 |
| `js/pages/instances/importwizard.js` | 203 |
| `js/pages/instances/lazy.js` | 5 |
| `js/pages/instances/new.js` | 167 |
| `js/pages/instances/query.js` | 29 |
| `js/pages/instances.js` | 120 |
| `js/pages/modpacks/flow.js` | 80 |
| `js/pages/packs/head.js` | 21 |
| `js/pages/packs/resource.js` | 103 |
| `js/pages/packs/row.js` | 54 |
| `js/pages/packs/shader.js` | 104 |
| `js/pages/packs.js` | 145 |
| `js/pages/security/audit.js` | 46 |
| `js/pages/security/data.js` | 50 |
| `js/pages/security.js` | 49 |
| `js/pages/settings/about.js` | 48 |
| `js/pages/settings/background.js` | 44 |
| `js/pages/settings/hero.js` | 23 |
| `js/pages/settings/java.js` | 53 |
| `js/pages/settings/launcher.js` | 64 |
| `js/pages/settings/layout.js` | 69 |
| `js/pages/settings/motion.js` | 38 |
| `js/pages/settings/panorama.js` | 69 |
| `js/pages/settings/presets.js` | 94 |
| `js/pages/settings/sections.js` | 86 |
| `js/pages/settings/setup.js` | 24 |
| `js/pages/settings/skin_source.js` | 88 |
| `js/pages/settings/storage.js` | 31 |
| `js/pages/settings/theme.js` | 146 |
| `js/pages/settings/updates.js` | 84 |
| `js/pages/settings.js` | 84 |
| `js/pages/skin.js` | 124 |
| `js/pages/trash.js` | 88 |

## Dialog call sites
- `js/components/dialog.js:36` openDialog
- `js/components/dialog.js:64` confirmDialog
- `js/components/dialog.js:67` openDialog
- `js/components/external.js:13` confirmDialog t('external.open_host'
- `js/components/health.js:65` openDialog t('health.name_will_probably_not_start'
- `js/components/login.js:33` openDialog account ? t('login.sign_in_as'
- `js/components/name_dialog.js:23` openDialog
- `js/components/packreview.js:91` openDialog `${inst ? t('packreview.import') : t('common.install')} ${r.name}`
- `js/components/removal.js:21` openDialog
- `js/components/risk.js:15` openDialog red ? t('risk.this_can_run_code_you_did') : t('risk.change_a_launch_setting')
- `js/components/safemode.js:9` confirmDialog t('safemode.start_name_in_safe_mode'
- `js/components/shortcuts.js:23` openDialog tr('shortcuts.keyboard_shortcuts')
- `js/pages/accounts/rows.js:25` confirmDialog t('common.remove_name'
- `js/pages/accounts/rows.js:29` confirmDialog t('accounts.sign_out_name'
- `js/pages/design/overlays.js:28` openDialog
- `js/pages/design/overlays.js:38` confirmDialog t('gx.delete_world_title')
- `js/pages/design/shell.js:20` openDialog t('gx.shell_dialog_title')
- `js/pages/discover/install.js:17` openDialog
- `js/pages/discover/versions.js:62` openDialog t('discover_versions.title_versions'
- `js/pages/home/servers.js:27` openDialog t('home_servers.add_a_server_to_home')
- `js/pages/home/servers.js:52` confirmDialog t('common.remove_name'
- `js/pages/instance/backups.js:18` confirmDialog t('instance_backups.delete_this_backup')
- `js/pages/instance/export.js:65` openDialog t('instance_export.export_name'
- `js/pages/instance/fastmods.js:20` openDialog tr('instance_fastmods.performance_mods')
- `js/pages/instance/horizon_config.js:23` openDialog file
- `js/pages/instance/horizon_convert.js:13` confirmDialog t(native ? 'channel.convert_title_native' : 'channel.convert_title_nightly')
- `js/pages/instance/horizon_pack.js:45` openDialog t('hmods.export_pack')
- `js/pages/instance/horizon_prepare.js:80` confirmDialog t('channel.base_title'
- `js/pages/instance/horizon_row.js:30` openDialog mod.name
- `js/pages/instance/horizon_sets.js:15` openDialog t('hmods.save_set')
- `js/pages/instance/horizon_trust.js:37` openDialog t('horizon_native.trust_title')
- `js/pages/instance/horizon_updates.js:32` openDialog t('hmods.updates_title')
- `js/pages/instance/issues.js:24` openDialog tr('instance_issues.ignore_this_warning_2')
- `js/pages/instance/loader.js:37` openDialog t('common.mod_loader')
- `js/pages/instance/repair.js:69` confirmDialog tr('instance_repair.reset_the_config_folder')
- `js/pages/instance/servers.js:26` openDialog existing ? t('instance_servers.edit_server') : t('instance_servers.add_server')
- `js/pages/instance/servers.js:59` confirmDialog t('common.remove_name'
- `js/pages/instances/importwizard.js:96` openDialog t('import.title')
- `js/pages/instances/new.js:122` openDialog
- `js/pages/security/audit.js:25` confirmDialog t('security_audit.clear_the_audit_log')
- `js/pages/security/data.js:26` openDialog t('security_data.export_diagnostics')
- `js/pages/security/data.js:36` confirmDialog t('security_data.clear_caches')
- `js/pages/security/data.js:40` confirmDialog t('security_data.forget_stored_sign_ins')
- `js/pages/settings/presets.js:55` confirmDialog t('appearance.delete_preset'
- `js/pages/settings/theme.js:78` confirmDialog tr('appearance.delete_theme'
- `js/pages/settings/updates.js:31` confirmDialog tr('settings_updates.install_vortexmc_latest'
- `js/pages/skin.js:89` confirmDialog t('skin.use_the_default_skin')
- `js/pages/trash.js:34` confirmDialog tr('trash.already_exists')
- `js/pages/trash.js:40` confirmDialog tr('trash.delete_label_for_good'
- `js/pages/trash.js:45` confirmDialog tr('trash.empty_the_trash')

## Default browser controls still on screen
- file (4): `js/components/dropzone.js:12`, `js/pages/settings/presets.js:78`, `js/pages/settings/theme.js:104`, `js/pages/skin.js:94`
- range (2): `js/components/colorpicker.js:38`, `js/components/controls.js:73`
- search (9): `js/components/menu.js:25`, `js/pages/design/fields.js:27`, `js/pages/discover/horizon.js:104`, `js/pages/discover.js:184`, `js/pages/instance/console.js:43`, `js/pages/instance/mods.js:29`, `js/pages/instance/screenshots.js:112`, `js/pages/instances.js:87`, `js/pages/packs/resource.js:24`
- select (1): `js/components/controls.js:89`

## Bridge (frozen: brief rule 1)
243 methods, 243 named in UI JS.
- `api.py` (10): app_info get_config set_config get_paths open_folder get_log_tail list_tasks start_demo_task cancel_task report_ui_error
- `api_accounts.py` (13): list_accounts add_offline_account remove_account set_active_account sign_out_account start_microsoft_login open_microsoft_login get_account_skin get_skin_profile upload_skin set_skin_variant reset_skin set_cape
- `api_app.py` (7): get_integrations check_for_updates install_update report_startup window_action window_resize quit_app
- `api_appearance.py` (7): export_theme import_theme export_preset import_preset set_background clear_background reset_appearance
- `api_content.py` (8): search_content list_content_categories list_content_versions plan_content_install install_content list_installed_content list_instance_worlds open_content_page
- `api_feel.py` (11): list_downloads resume_downloads pause_download dismiss_downloads list_trash restore_trash purge_trash empty_trash prefetch cancel_prefetch save_session
- `api_game.py` (15): list_versions list_instances get_instance create_instance update_instance instance_delete_info delete_instance open_instance_folder launch_instance stop_instance get_console export_console list_java install_java remove_java
- `api_health.py` (9): check_health health_summaries fix_health_issue ignore_health_issue unignore_health_issue repair_instance reinstall_loader reset_instance_config restore_instance_config
- `api_home.py` (17): get_onboarding set_onboarding_step finish_onboarding restart_onboarding get_data_folder choose_data_folder reset_data_folder restart_app list_notifications mark_notification_read mark_all_notifications_read dismiss_notification clear_notifications list_home_servers add_home_server remove_home_server ping_home_servers
- `api_home_media.py` (9): add_panorama remove_panorama list_game_panoramas read_game_panorama set_custom_skin clear_custom_skin get_home_stats get_cursor_support get_cursor_position
- `api_horizon.py` (13): horizon_status horizon_check_update horizon_install horizon_remove_build horizon_prepare horizon_mods open_horizon_mods horizon_server_status horizon_server_setup horizon_server_start horizon_server_stop horizon_server_logs horizon_server_command
- `api_horizon_mods.py` (21): horizon_registry_search horizon_registry_project horizon_registry_install horizon_check_updates horizon_update_mods horizon_rollback_mods horizon_reveal_mod horizon_sets horizon_set_save horizon_set_remove horizon_set_switch horizon_set_undo horizon_pack_review horizon_pack_install horizon_pack_discard horizon_pack_export_plan horizon_pack_export horizon_configs horizon_config_read horizon_config_write horizon_config_undo
- `api_horizon_native.py` (16): horizon_native_view horizon_native_add_file horizon_native_add_folder horizon_native_add_dropped horizon_native_toggle horizon_native_remove horizon_native_review horizon_native_confirm horizon_native_build horizon_native_log horizon_instance_builds horizon_channel_status horizon_update_instance horizon_native_base_status horizon_native_move_base horizon_convert_instance
- `api_import.py` (5): list_import_sources pick_import_folder review_source_import install_source_import discard_source_import
- `api_loaders.py` (3): list_loader_games list_loader_versions set_instance_loader
- `api_media.py` (16): list_screenshots screenshots_signature latest_screenshot get_screenshot_wallpaper set_screenshot_wallpaper put_screenshot_thumb delete_screenshot delete_screenshots save_screenshot_as export_screenshots open_screenshots_folder list_servers add_server update_server remove_server ping_servers
- `api_modpacks.py` (10): pick_modpack_file fetch_modpack review_modpack discard_modpack install_modpack get_modpack_info check_modpack_update update_modpack preview_modpack_export export_modpack
- `api_mods.py` (7): list_mods set_mod_enabled remove_mod undo_mod_change check_mod_updates update_mods switch_mod_version
- `api_packs.py` (18): packs_view pack_thumbnail set_pack_enabled reorder_packs remove_pack undo_pack_change check_pack_updates update_packs switch_pack_version add_pack_file add_pack_dropped set_active_shader save_shader_preset apply_shader_preset restore_shader_preset delete_shader_preset shader_engine_offer install_shader_engine
- `api_perf.py` (5): get_performance apply_jvm_preset fast_mode_catalog install_fast_mods create_fast_instance
- `api_security.py` (13): get_security_status clear_caches clear_stored_tokens preview_diagnostics save_diagnostics list_audit_log clear_audit_log launch_safe_mode verify_instance_files get_verify_report pick_instance_zip review_instance_import install_instance_import
- `api_worlds.py` (10): list_worlds open_world_folder world_delete_info delete_world backup_world backup_instance list_backups restore_backup delete_backup open_backups_folder

## Events
- Emitted by Python: accounts console downloads game health login notifications presence task trash update update_result
- Listened to in JS: accounts console downloads game health login notifications presence task trash update update_result

## Settings keys (frozen on-disk format until a phase bumps the schema)
`ui` `theme` `accent` `colors` `nav` `tabs_order` `tabs_hidden` `density` `radius` `font` `bg_image` `bg_blur` `bg_dim` `glass_intensity` `reduced_transparency` `reduced_motion` `language` `splash` `lite` `hero` `hero_particles` `hero_parallax` `hero_skin` `hero_cycle` `hero_tint` `hero_accent_app` `sound` `sound_volume` `auto_degrade` `degrade` `nav_compact` `title_bar` `palette_recent` `instances_view` `instances_sort` `launcher` `minimize_on_launch` `check_updates` `tray` `close_to_tray` `discord_rpc` `discord_detail` `start_on` `prefetch` `downloads` `max_parallel` `resume` `trash` `keep_days` `max_mb` `session` `route` `scroll` `instance` `tab` `query` `filters` `window` `width` `height` `x` `y` `maximized` `onboarding` `state` `step` `skipped`

## Mock flags (`/?mock=1&...`)
`accent` `ambient` `ambp` `autodegrade` `backdrop` `bg_blur` `bg_dim` `bg_image` `border` `colors` `cursor` `cycle` `datafolder` `degrade` `density` `discord` `downloads` `engine` `fail` `firstrun` `font` `gblur` `glass` `gopacity` `gsat` `hero` `hue` `lite` `motion` `nav` `notifications` `packs` `parallax` `particles` `preset` `radius` `rail` `registry` `scale` `seed` `servers` `shadow` `skin` `slow` `sound` `splash` `spot` `step` `strength` `surface` `theme` `time` `tint` `titlebar` `transparency` `trash` `tray` `update` `warmth`

## Strings by area
gx 304 appearance 104 hmods 95 packs 78 horizon_native 67 import 66 common 63 gx_alive 56 login 50 horizon 44 packreview 43 settings 38 channel 36 discover 34 accounts 31 shots 31 trash 31 design_motion 30 instances 30 settings_panorama 29 palette_items 28 settings_launcher 28 settings_skin 28 instance_repair 26 settings_updates 26 skin 26 design_foundations 25 security_data 25 security_audit 24 discover_versions 23 settings_layout 23 instance_mods 22 alive 21 discover_filters 21 instances_new 20 presets 20 settings_hero 20 dev 19 instance_settings 19 tasks 19 instance_servers 18 wizard_instance 18 home_servers 17 instance_console 17 instance_performance 17 instance_worlds 17 instance_issues 16 instance_modpack 16 settings_java 16 settings_theme 16 instance_backups 15 security 15 discover_install 14 downloads 14 horizon_server 14 instance_export 14 palette 14 shortcuts 14 home_horizon 13 removal 13 shell 13 health 12 home_side 12 datafolder 11 gx_content 11 instance_overview 11 play 11 gx_acct 10 home_launch 10 home_status_panel 10 instance 10 instance_mods_row 10 lightbox 10 export 9 notify 9 settings_background 9 states 9 wizard_welcome 9 format 8 gx_sys 8 loaderpicker 8 settings_storage 8 whatsnew 8 wizard_done 8 color 7 contentcard 7 design 7 home_info 7 instance_fastmods 7 instance_loader 7 issues 7 modpacks_flow 7 wizard_import 7 gx_inst 6 home 6 performance 6 ui 6 wizard_index 6 hero_stage 5 home_plain 5 instance_content 5 instance_horizon 5 risk 5 settings_setup 5 wizard_profile 5 accountmenu 4 avatar 4 dropzone 4 external 4 home_status 4 instance_screenshots 4 menu 4 notify_item 4 safemode 4 wizard_folder 4 api 3 app 3 home_scene 3 mods 3 routes 3 toast 3 wizard_look 3 home_quick 2 instance_card 2 instances_fast 2 storage 2 wizard 2 common_server 1 fastlist 1 hero_skin_model 1 hero_skin_preview 1 home_update 1 modpack 1 skinviewer 1 startup 1

## Icons in the sprite
activity arrow-left arrow-up bell box bug check check-check chevron-down chevron-left chevron-right chevron-up circle-check circle-help circle-x clock compass copy cpu download ellipsis external-link eye eye-off folder folder-open globe grip-vertical hard-drive house image info layers layout-grid lightbulb list list-checks lock minus package palette pause pencil play plus puzzle refresh-cw rotate-ccw search server settings shield-check sliders-horizontal sparkles square terminal trash-2 trending-down trending-up triangle-alert upload user wifi-off wrench x zap

## Raw colors and curves in non-mock JS
- `js/color_core.js`: 68
- `js/components/colorpicker.js`: 1
- `js/pages/design/choices.js`: 2 (allowed by test_design)
- `js/presets.js`: 22
- `js/theme_audit.js`: 4

## Selectors pinned by tests (a restyle may need to update these, brief rule 1)
277 distinct selectors in 19 test files; 225 CSS classes appear in test text.
- `test_theme_browser.py`: 64
- `test_hero_browser.py`: 53
- `test_shell_browser.py`: 46
- `test_home_browser_p5.py`: 45
- `test_palette.py`: 45
- `test_instances_browser.py`: 38
- `test_motion_browser.py`: 34
- `test_system_browser.py`: 34
- `test_content_browser.py`: 31
- `test_horizon_ui_browser.py`: 29
- `test_media_browser.py`: 29
- `test_a11y_browser.py`: 21
- `test_import_browser.py`: 19
- `test_packs_browser.py`: 18
- `test_security_browser.py`: 16
- `test_alive_browser.py`: 14
- `test_home_browser.py`: 12
- `test_login_browser.py`: 8
- `test_ui_browser.py`: 8
