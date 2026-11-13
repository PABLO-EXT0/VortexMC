# Prompt 01c: Crit layout, finish what is left (steps 2 to 7) (paste into a new session)

Read `docs/layouts/Crit/PROMPTS/SHARED.md` first and follow it, then `docs/layouts/Crit/NEXT.md` (what is built, what is missing, known gaps, the baseline of tests that already fail) and `docs/layouts/Crit/PLAN.md` (Revision 2 and 9b/9c; its status line lists the decisions made later). **Do not re-plan and do not re-ask what the plan answered.** Run `git log --oneline` to see what exists; the layout is `critlayout`, code in `vortexmc/ui/js/layouts/critlayout/`, CSS in `vortexmc/ui/css/layouts/critlayout*`, tests `tests/test_critlayout.py` and `tests/test_critlayout_pages.py`. References: the 22 images in `docs/layouts/Crit/Reference/`; Crit source: unzip `docs/layouts/Crit/Reference/crit-launcher-main.zip` to `/tmp/crit-src`, outside the repo.

Work in this order, **one commit each**, run the tests you touched plus `tests/test_design.py`, `test_i18n.py`, `test_ui_wiring.py`, `test_ui_bundle.py` before each commit, and rebuild with `python tools/build_ui.py`; run the whole suite and `tests/perf_budget.py` at the end and compare with a clean `git worktree` of `61606b4` (NEXT.md lists the failures that already exist; the serial suite takes about 25 minutes, run it in the background). `docs/layouts/` is gitignored: add docs with `git add -f`. Never add a `Co-Authored-By` trailer or a "Generated with Claude Code" line (`.claude/CLAUDE.md`). After each user-visible step, stop and ask the owner to test before the next (they asked for this).

**Step 1 (Skins and Capes, with offline capes for Horizon and Java) is done, tested by the owner and committed: do not redo it; `NEXT.md` lists it and the lessons learned.** Start at step 2; renumbering below is unchanged.

2. **Add account modal** (`AddAccount2.png`): Ely.by, Microsoft (plain grey glyph, not Microsoft's logo), Offline, over the Accounts modal, using VortexMC's existing sign-in logic.
3. **Settings modal pages** (`Settings.png`, `ThemesLeather.png`): General, Personalization, Themes (layout cards, accent row), Credits (add Crit's MIT credit), then Downloads, Storage, Security, Updates; every settings control key stays reachable (the golden test must keep passing).
4. **Servers page** (`Servers.png`): Crit's frame (dashed empty card, New) over VortexMC's Horizon dedicated servers; keep the Horizon runtime reachable.
5. **Home pieces:** decide with the owner where stats, servers, status, Horizon, the health badge and the quick-launch row live, since Home's card is the Changelog alone by their request (ask once, then build).
6. **Addons gaps:** the source toggle beside the kind switch, a Search button, and "With dependencies" if the install flow can offer it as a separate action.
7. **QA and docs:** add the new screens to `tools/critlayout_qa.py`, review the side-by-sides at each screenshot's own size plus 900/1100/1400, dark/light and Lite, update `docs/layouts/Crit/FIDELITY.md` and `NEXT.md`.

Final report per SHARED.md, plus: every test that failed and whether it also fails on the baseline.

Layouts 02 to 06 (`PROMPTS/02-leather.md` to `06-modrinth.md`) may start once steps 1 to 4 are merged; they reuse `vortexmc/ui/js/layouts/critlayout/` (`kit.js`, `modals.js`, `modalroutes.js`).
