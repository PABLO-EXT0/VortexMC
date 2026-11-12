# UI Redesign Rules

These rules apply to every session of the UI redesign. Read this file first, then `PROGRESS.md`.

## Scope
- Redesign the whole UI at `vortexmc/ui`: visuals, settings, themes, customization, performance.
- Do not change Python backend logic (`vortexmc/api*.py`, `vortexmc/core`, `vortexmc/services`). If a backend change seems necessary, stop and ask.

## Hard constraints
1. **Bridge is frozen.** Keep every `window.pywebview.api.*` method name, argument and return shape, and every `__vx_emit` event name and payload, exactly as they are. `api.js` stays compatible.
2. **No framework.** Vanilla JS/CSS. A bundler/minifier (e.g. esbuild) is allowed.
3. **No lost features.** Every page, setting, theme option, customization option and shortcut listed in `UI_INVENTORY.md` must stay reachable, except the deleted layouts (see below).
4. **Saved data must still load.** Existing saved themes, customization values and settings must render correctly. If a format changes, write a migration and a test that loads old saved data.
5. **Tests stay green.** Run the test suite and `tests/perf_budget.py` before every commit. Do not weaken or delete tests to make them pass (except tests that only cover deleted layouts).
6. **One commit per page or per logical step**, with a clear message. Never mix unrelated changes in one commit.
7. **Secrets.** Never read, print, copy or commit `config.local.json` or any API key.

## Layouts
- The original **VortexMC layout is the only layout that stays.**
- Delete every other layout completely: CSS, JS, markup branches, settings entries, previews, assets, tests, docs and i18n strings.
- **Keep a clean layout registry/switching mechanism** so a new layout can later be added as one self-contained module without touching unrelated code. Document it in `LAYOUT_GUIDE.md`.
- Any saved setting that points to a deleted layout must fall back to the VortexMC layout through a migration (no blank screens, no errors). Add a test for it.
- All other customization (themes, accents, density, etc.) stays and must work with the VortexMC layout.

## Design system
- One tokens file (color, type, spacing, radius, blur, shadow, motion) that all styles read from. No hard-coded colors or sizes in components.
- Themes are token sets. Support live preview, JSON import/export, per-page accent override, and Lite / reduced-motion presets.
- Respect `prefers-reduced-motion`. Keep contrast accessible and keyboard focus visible.

## Performance
- Bundle and minify UI code into few files, lazy-load heavy modules (e.g. `skinview3d`) and page code on route entry.
- Keep GPU-heavy effects (backdrop blur, grain, 3D) cheap, pause them when hidden or unfocused.
- Remove bridge polling: wait for `pywebviewready`.
- Measure before and after with a trace, report numbers. Do not optimise on guesses.

## Tooling
- Graphify is installed. Follow the Graphify instructions in `CLAUDE.md`. Consult `graphify-out/` (report and graph) before grepping, and use it to find callers, bridge calls and references. Refresh the graph after commits that add, move or delete files. If the graph disagrees with the code, trust the code and rebuild the graph.
- Use `tools/ui_qa.py` to screenshot pages (at 3 window sizes) after each page is rebuilt.

## Working method
- Audit before fixing. Rank issues, fix in priority order.
- Keep the old UI recoverable via git history or a branch.
- End every session by updating `PROGRESS.md`: what was done, what is next, open questions, any risks.
- When unsure about a design decision, propose options and wait for approval instead of guessing.
