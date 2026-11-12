# PROGRESS

Rules: `UI_REDESIGN_RULES.md` (lives in the main checkout; not yet committed, untracked there).

## Session 1: audit and plan (no code changed)
Done (documents only, nothing committed):
- `UI_INVENTORY.md`: routes, settings, themes, customization, shortcuts, events, 247 bridge methods with callers, every layout with its files.
- `UI_AUDIT.md`: ranked visual/consistency/performance findings with file:line.
- `LAYOUT_REMOVAL_PLAN.md`: what is deleted, what stays, registry shape, fallback migration, order of work.
- `DESIGN_DIRECTIONS.md`: two directions with tokens.

## Waiting on you
1. Approve (or change) `LAYOUT_REMOVAL_PLAN.md`, including option A vs B for the one-line backend edit in `core/config.py`.
2. Pick design direction A or B.

## Next (after approval)
Fallback + tests, delete layouts, tokens file, Settings rebuild, bundling and `pywebviewready` wait, `LAYOUT_GUIDE.md`.

## Open questions
- Is back/forward in the top bar wanted in the VortexMC layout? (only some deleted layouts showed it)
- Font list: five fonts in `FONTS` are not in docs; keep all?

## Risks / not verified
- `tools/ui_qa.py` was not run: Playwright and Chromium are not installed here. Findings come from a pane-driven probe at 1100 px plus source reading; no 900/1400 px or non-dark-theme sweep, no saved screenshots, no `perf_budget.py` baseline yet. Install `pip install -r requirements-dev.txt && playwright install chromium` to run them.
- Graphify: no `graphify-out/` exists in this worktree or the main checkout, so it was not consulted; I used source reads and `tools/ui_inventory.py`. Build it with `/graphify` if you want it for later sessions.
- `UI_REDESIGN_RULES.md` is untracked in the main checkout only; this worktree does not contain it.
