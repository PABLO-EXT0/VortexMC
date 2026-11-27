# UI polish plan (1.3.0)

Owner's verdict (2026-11-22): the UI is 4/10: laggy and stuttery, no animation, ugly. Wants a complete overhaul.
Ship 1.2.0 first as the base. Total about 2.5 to 3 weeks (estimate). Not started.

## Likely causes (not measured)
Nothing animates; software renderer repaints large areas; skin figure renders on its own thread; long lists build every
row; inconsistent spacing and type; weak hover/press states; flat panels; data-dump pages such as Horizon.

## Phases
| # | Phase | Days | Done when |
|---|-------|------|-----------|
| 1 | Measure and define "good": frame times per page, scroll, dialog open (real window); rank offenders; owner sends 3-5 reference screenshots; write a style sheet (colours, radii, spacing, type, shadows) | 1-2 | score sheet exists and owner agreed the look |
| 2 | Motion system: shared durations/easing; hover/press on buttons, rows, tiles; page, dialog, popup, dropdown, toast, tab transitions; loaders | 3-4 | owner approves in live preview |
| 3 | Performance (parallel with 2): repaint only what changed, on-screen rows only, off-thread image decode, smooth wheel scroll; keep ~60-75 MB idle | 3-4 | score sheet re-run |
| 4 | Visual overhaul of the VortexMC layout, page by page: Home, Instances, Discover, Accounts, Settings, Skins, Horizon | 5-6 | before/after shot and owner OK per page |
| 5 | Other layouts: motion and performance only (Prism, XMCL, Crit, Leather stay 1:1 with `docs/layouts/`); restyling adds ~1 week | 3-4 | same checks |
| 6 | Real-window pass, Windows laptop test, version bump, owner pushes | 2-3 | released |

## Decisions the owner still has to make
1. Software renderer (recommended: low RAM) or opt-in GPU renderer (smoother, ~100-200 MB more, more Windows risk)?
2. Which apps should it feel like?
3. Do the four alternate layouts stay 1:1?
