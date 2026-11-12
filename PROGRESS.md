# PROGRESS

Rules: `UI_REDESIGN_RULES.md`.

## Decisions (approved)
- Layout removal plan approved; tag `pre-layout-removal` exists (it points at the "Redesign UI" commit 856c5eb, before any removal).
- Single backend edit allowed: `LAYOUTS = ("vortex",)` in `core/config.py` (done) plus its tests.
- Design direction **A "Deep water" refined** (DESIGN_DIRECTIONS.md).

## Session 1: audit and plan (done)
UI_INVENTORY.md, UI_AUDIT.md, LAYOUT_REMOVAL_PLAN.md, DESIGN_DIRECTIONS.md. Committed as f8fa75a (they were still untracked when I started; the commit you made contained only the rules file and .gitignore).

## Session 1 follow-up: screenshot audit (done)
Playwright's Chromium was not actually installed on this machine (`~/.cache/ms-playwright` missing), so I ran `playwright install chromium` here. `ui_qa.py crawl`: 0 problems. 234 screenshots (6 themes x 900/1100/1400). Five new findings (24-28) added to UI_AUDIT.md. Screenshots are in `ui_qa_out/shots/` (git-ignored).

## Session 1.5: layout removal (done, commit 0a62a3a)
- Deleted 15 layout stylesheets, `tools/layout_audit.py`, the layout-only branches (changelog card, account kind, nav separators, launch sub-line/glyph, top-bar back/forward), 26 i18n strings, picker CSS kept for the future picker.
- Registry kept with one entry; Settings > Layout hides the picker while only one layout exists. `LAYOUT_GUIDE.md` written; `docs/STATE.md` updated.
- Tests: `tests/test_layout_fallback.py` (all 14 deleted ids load as vortex and keep nav/density/accent/radius); `tests/test_layouts.py` rewritten for one layout (browser tests run, Chromium present). Golden Home snapshot pruned to vortex.
- Full suite: 14 failures, all present on the untouched main checkout too: 9 `release_info`/secrets (STATE.md known), 4 splash/motion/content (`test_motion::infinite_animation`, `test_design[splash.css]`, `test_content_browser::browse_only_install`, `test_hero_browser::splash_off_by_default`) and 1 timing-flaky `test_motion_browser` skeleton test (also flaky before). I fixed one regression I caused (`test_ui_wiring` bare-null heuristic) and nothing else is new.
- Measured, headless Chromium, mock, median of 5 cold loads: requests 212 -> 197, stylesheets 65 -> 50, CSS 273 -> 235 KB, total decoded 1090 -> 1037 KB, first contentful paint 316 -> 252 ms. `tests/perf_budget.py` did not run (its backend step prints nothing on Python 3.14, same on the old tree), so the budget script has no numbers yet.

## Session 1.6: layout leftovers (done)
Session 1.5 had kept the picker machinery. Now removed: `js/layouts/thumb.js`, `css/layouts/base.css` (the two `.account-*` rules moved to `shell.css`, the `<link>` dropped), the Settings > Layout picker, the `thumb` field and `SHELL_PARTS` in the registry, 2 picker i18n keys. Registry, `layouts.js` (`layoutOf` falls back to `vortex`), `data-layout` and `LAYOUT_GUIDE.md` stay; the guide says the second layout re-adds the picker. Grep for the 14 ids, `layouts/<id>.css`, `thumb.js`, `layout-mini`: only history docs (UI_INVENTORY, LAYOUT_REMOVAL_PLAN) mention them. Fallback tests unchanged and green (`test_layout_fallback.py`, `?layout=crit` browser test). Screenshots: 74 (every route, 900 and 1400, dark), 0 console errors. Full suite: 12 failures, all the known `release_info`/secrets, splash and motion ones, plus `test_hardening_runtime` which fails only under full-suite load and passes alone. `tests/perf_budget.py` fixed (its backend child printed through `os._exit` without flushing; now `flush=True`). Numbers: import 932 ms, ready 1164 ms, idle RSS 70 MB; first paint 260 ms, usable 783 ms, 196 requests, 1033 KB, heap 2.8 MB, route switch 102 cold / 55 warm ms, 600 mods and 5000 console lines at 60 fps, no page errors. Graph not rebuilt.

## Next
1. Tokens consolidation: one tokens file, remove duplicated neutrals (`color_core.js` / `presets.js` / themes), per-page accent override, theme JSON import/export check.
2. Settings rebuild (rows, Appearance as a preview + groups, merge look settings; findings 1-4, 24-25).
3. Bundling/minifying (esbuild), lazy-load heavy modules, wait for `pywebviewready` only, remove bridge polling; measure with a trace.
4. Home hero density (finding 28), builder convergence.

## Open questions
- Fix or quarantine the 4 pre-existing splash/motion/content test failures? They are unrelated to layouts.
- Font list: five fonts in `FONTS` are not in docs; keep all?
- `graphify-out/` is untracked; commit or ignore?

## Risks
- No real WebView2/WebKitGTK/GPU measurement; axe not run.
- Users who picked a deleted layout keep its nav/density/colours (intended) but not its arrangement.
