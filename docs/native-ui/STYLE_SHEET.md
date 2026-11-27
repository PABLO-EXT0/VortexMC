# Style sheet, VortexMC layout (proposed, 1.3.0)

Scope: the VortexMC layout only. Prism, XMCL, Crit and Leather stay 1:1 with `docs/layouts/` (motion and performance only).
**Chosen by the owner (2026-11-27): B Graphite.** Applied to the VortexMC layout's dark theme only
(`colorcore.rs` `GRAPHITE`); the other themes and layouts are unchanged. The accent stays the user's setting (default
`#f7a830`). Corner radius is the user's setting times 2/3 (default 12 draws as 8, small 5, large 12). The Ember and
Aurora columns are the rejected options, kept for the record.

```bash
tools/preview.sh --shot vortex home 1100x760 dark out.png   # the vortex layout's "dark" preview is Graphite
```

## Colours

| Token | Current | A Ember | B Graphite | C Aurora |
|---|---|---|---|---|
| bg | #081116 | #100e0d | #0b0c0e | #0c0e1a |
| surface-1 (card, rail) | #0f1920 | #191614 | #131518 | #141728 |
| surface-2 (control) | #172229 | #231f1c | #1b1e22 | #1d2138 |
| surface-3 (hover) | #202d34 | #302a26 | #272b31 | #2a2f4d |
| border | #2c3941 | #2e2925 | #23272d | #282d48 |
| text-1 | #e8eef1 | #f4efea | #eceef1 | #eef0ff |
| text-2 | #b1bcc4 | #c4bab1 | #b3b9c2 | #bcc1e0 |
| text-3 | #93a1a9 | #9d9289 | #8b929c | #9298bd |
| accent / on-accent | #f7a830 / #081116 | #ff9f43 / #1a0f05 | user's (#f7a830) | #8b7cff / #0c0e1a |
| accent-text, focus | #f1c47d | #ffc285 | from the accent | #b6adff |
| radius sm / md / lg | 8 / 12 / 18 | 10 / 14 / 20 | 5 / 8 / 12 | 12 / 16 / 24 |
| lowest text contrast (text-3 on surface-3) | 5.3 | 4.7 | 4.5 | 4.6 |

- **A Ember:** warm charcoal, orange-amber, soft corners. Closest to today's brand.
- **B Graphite (chosen):** neutral near-black, quiet borders, tight corners; accent only on actions and selection.
  Mod pictures and skins carry the colour.
- **C Aurora:** indigo with violet accent, large corners. The most "new".

Status colours (ok `#52db9c`, warn `#ead956`, info `#6bc3f4`, danger `#fd736f`) are unchanged.
Use: bg 60, surfaces 30, accent 10. One filled accent button per view region.

## Spacing, size
4 px grid: `space-1..6` = 4, 8, 12, 16, 20, 24; page padding 24; section gap 24, inside cards 16, between related lines 4.
Controls 28 / 36 / 44 px. Rows 44 (two lines) or 32. Replace literals with tokens as each page is redone.

## Type (Onest; Bricolage Grotesque for page and dialog titles)

| Role | Size / weight | Token |
|---|---|---|
| Caption, badge | 12 / 400-600 | fs-xs |
| Secondary | 13 / 400 | fs-sm |
| Body, controls | 14 / 400-500 | fs-md |
| Card title | 16 / 600 | fs-lg |
| Section, dialog title | 20 / 600 | fs-xl |
| Page title | 28 / 700 | fs-2xl |

Nothing below 12. Hero title on Home is the one exception (scales with the window).

## Elevation
Software renderer: no blur. Level 0 page (bg); 1 card (surface-1, 1 px border); 2 control and hover (surface-2/3);
3 overlay (surface-1, border, `Elev` **behind** the surface, never on top of it; see score sheet V1).
Scrim: black 65%.

## Motion (implemented: `ui/motion.slint`)

| Token | Time | Use |
|---|---|---|
| dur-1 | 90 ms | menu row highlight, small hover colours |
| dur-2 | 150 ms | hover/press release, popup, page fade, scrim, palette |
| dur-3 | 220 ms | dialog and toast arrive, tab underline |
| dur-4 | 360 ms | rail width, splash |

| Easing | Value | Use |
|---|---|---|
| out | cubic-bezier(0.05, 0.7, 0.1, 1) | arriving |
| standard | cubic-bezier(0.2, 0, 0, 1) | changing in place |

| Event | Motion |
|---|---|
| Page | fade in, dur-2 |
| Dialog | scrim fade; frame fades and rises 12 px, dur-3 |
| Popup, dropdown | fade, slides 6 px out of its trigger, dur-2 |
| Toast | fades and rises 16 px, dur-3 |
| Palette | fade, drops 8 px, dur-2 |
| Press | 14% ink tint at once; release eases dur-2. Hover 7% |
| Tab | underline grows from the centre, dur-3 |
| Busy | three pulsing dots |

Rules: durations always from `Theme.dur-*` (reduced motion zeroes them); entrances use `Appear` (off unless
`Motion.enter`, which only the real window sets); no entrance animation on list items while lists are rebuilt (L1);
no movement larger than 16 px; exits are instant.

## Shots (`docs/native-ui/shots/ui-polish/`)
`graphite.jpg` (applied); `before.jpg`; `directions-<page>.jpg` (current, Ember / Graphite, Aurora); `motion-frames.jpg` and
`motion-toast-palette.jpg` (left mid-animation, right settled, durations stretched to 9 s; the first "early" page
frame is black because the window was not mapped yet).
Graphite changes colour and corner radius only: layout work is phase 4.
