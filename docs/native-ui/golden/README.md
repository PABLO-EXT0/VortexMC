# Golden screenshots (webview UI, the visual spec)

Made by `python tools/native_ui/capture_golden.py` (mock mode, clock and random frozen, motion still, 64-colour PNG).
Name: `<layout>-<theme>-<locale>-<W>x<H>-<screen>.png`. Layout `vortex` has all 6 themes; the other four layouts have
`dark`, `light`, `glass-dark`. Sizes 1100x800 and 1400x900. Screens: the 9 routes in `tools/ui_snapshot.py PAGES` plus
`palette`, `shortcuts`, `instance`, `new-instance`.

Known gaps (the capture run reported them; fix the selectors, do not hide them):
- `instance` and `new-instance` are missing for `prismlayout`, `critlayout` and `leatherlayout` (36 shots): the click
  selectors in `tools/ui_snapshot.py ACTIONS` match the vortex layout's markup only. `xmcllayout` has them.
- Only one locale (`en`) exists in `vortexmc/ui/js/i18n/`, so there is no second-locale set.
- The shots are viewport size, not full page; long pages (settings, design) need scrolled shots before U7.

Per-page interaction lists for U9 are in `interactions.json` (`python tools/native_ui/capture_golden.py interactions`).
