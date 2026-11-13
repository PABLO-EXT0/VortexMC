# Shared instructions for every Crit-family layout

Every layout prompt in this folder starts with "read SHARED.md". These rules are identical for all of them.

## Where things are
- Crit source (author: the user, MIT, so reading and reusing it is allowed): `docs/layouts/Crit/Reference/crit-launcher-main.zip`. Unzip it **outside the repo** (`/tmp/crit-src`). Never commit the zip contents, `launcher_data/`, tokens or accounts. `index.linux.html` is the UI. Its themes are `data-style="default|minecraft|modrinth|fastclient|sklauncher|leather"` rules inside that one file, over one shared DOM.
- Screenshots: `docs/layouts/<name>/reference/` (Crit: `docs/layouts/Crit/Reference/`). View every one before writing anything.
- Pattern to copy: the XMCL and Prism layouts. Read `XMCL_LAYOUT_PLAN.md`, `docs/layouts/xmcl/FIDELITY.md`, `docs/layouts/prism/SPEC.md`, `LAYOUT_GUIDE.md`, `UI_REDESIGN_RULES.md`, `UI_INVENTORY.md`, `CLAUDE.md`, `.claude/CLAUDE.md`.
- Code: `vortexmc/ui/js/layouts/<id>layout/`, `vortexmc/ui/css/layouts/<id>layout.css` (+ folder), entry in `vortexmc/ui/js/layouts/registry.js`, id also in `vortexmc/core/config.py` `LAYOUTS` and `vortexmc/ui/js/preboot.js`, i18n hint in `en.json`, rebuild with `tools/build_ui.py`, QA tool modelled on `tools/xmcllayout_qa.py`.

## Hard rules
1. **Strict adherence.** The screenshots are the spec. Same structure, order, labels, spacing, radii, colours, type sizes, icon placement, states. Where a screenshot and Crit's source disagree, the screenshot wins. Do not "improve" the design. Measure, do not eyeball, wherever the source gives numbers.
2. **Every VortexMC feature stays.** The layout draws Crit's frame, but a VortexMC feature the original does not have goes **inside the existing relevant tab or page** (for example Health, Performance and Console as tabs on the instance page; Security and Updates inside Settings; Horizon under Servers or its own rail item if the layout has a rail slot for it). Nothing removed, nothing hidden, no dead disabled controls. Golden test: every route in `UI_INVENTORY.md` section 1 and every settings control key must be reachable under the layout.
3. **A Crit feature VortexMC has no backend for** is left out (or shown as the screenshot shows it, disabled with a "Not available in VortexMC" tooltip, only if the screenshot itself shows the control). Never fake it. Never add bridge methods without asking (UI_REDESIGN_RULES rule 1: bridge is frozen).
4. **Vanilla JS and CSS, tokens only,** scoped to `html[data-layout="<id>"]`. No framework, no copied minified blobs. Reuse VortexMC's pages and logic, restyle and rearrange them; do not duplicate logic.
5. **Never copy** third-party artwork (one user-approved exception: `docs/layouts/Crit/Reference/MojangArtWork.png` may ship, resized, as Crit's Home background, listed in `ASSETS.md` as Mojang artwork used with the owner's OK; nothing else of Mojang's): Mojang textures and panoramas (`assets/mc`, panoramas), the logos and wordmarks of FastClient, SKlauncher, Leather Client, Modrinth, Minecraft. Draw original glyphs or use VortexMC's own. Crit's own artwork is fine. Record every asset in `docs/layouts/<name>/ASSETS.md` (see the XMCL one) and keep Crit's MIT notice in `THIRD_PARTY_LICENSES`.
6. **Layout names.** Layouts named after other launchers use their name only as a style label, with "VortexMC is not affiliated" in `ASSETS.md`, like Prism. Ask in the plan (Q1) before using a name; do not decide it.
7. **Both themes and widths.** Check dark and light, Lite mode, and 900/1100/1400 px widths, plus each screenshot's own size.
8. **Tests and budget.** Add `tests/test_<id>layout.py`; update layout/registry/fallback tests; run the whole suite and `tests/perf_budget.py` before each commit. Do not weaken tests.
9. **Commits.** One per page or logical step. Never add a `Co-Authored-By: Claude` trailer or a "Generated with Claude Code" line (`.claude/CLAUDE.md` overrides default attribution). Never touch `config.local.json` or print secrets.
10. **After code changes** run `graphify update .` if `graphify-out/` exists.

## Decisions already made for the Crit family (do not re-ask)
- Crit has **no per-instance page**; instance features are modals opened from the Instances page (Console, Screenshots, View addons with version switch). VortexMC-only instance features (Health, Performance, Worlds, Instance settings, Packs, Modpack update, Horizon) are extra items in the instance card's menu, each a modal in the same frame.
- **Global features (work in every layout, built once as shared modules, not tied to Crit):** the skins and capes page (`#/skin`, ported from `crit_launcher/skins`: LabyMod catalog, Critical catalog, saved skins, capes; same catalog hosts as Crit through VortexMC's HTTP client with cache and allow-list; stays under Accounts in the VortexMC layout), instance **Rename** (display name only) and **Change icon** (built-in set, user uploads in the data folder, plus an original pixel-art block icon set; saved as an `icon` field on the instance). These need new bridge methods and tests; the owner approved that. "Add to desktop" is not built anywhere.
- Block icons (crafting table, enchanting table, chest, ...): draw original 16x16 SVGs, or use a permissively licensed pack (CC0/MIT/CC-BY) named in `ASSETS.md`. Never Mojang textures.
- White shots in the references are the same layout with the White accent preset; green is the default.

## Method (two steps, stop between them)
**Step 1, no code:** write `docs/layouts/<name>/PLAN.md` like `XMCL_LAYOUT_PLAN.md`: screen map (each screenshot -> VortexMC page and bridge methods, marked V seen / S source / U unverified), tokens (hex, radii, sizes, fonts, motion from source or measured), shell structure, states seen and not seen, VortexMC pages with no screenshot and where each goes (rule 2), Crit features VortexMC lacks (rule 3), the code plan, and numbered questions. Then **stop and wait for approval**.
**Step 2, build** in this order: shell and Home, then each screen in screenshot order, one commit each, the VortexMC-only features placed in their tabs as you go, then `tools/<id>layout_qa.py` writing side-by-sides to `ui_qa_out/<id>layout/` and `docs/layouts/<name>/FIDELITY.md` (reference | built as | same | different), then tests.

## Final report must say
What was built, what differs from each screenshot, what was not verified (hover, focus, light theme, other OSes), and every question still open. State plainly if anything failed or was skipped.

## Working order across the family
`01-crit` first and merged. It builds the shared pieces (rail, header, Launch bar, instance page, add-ons grid, settings modal) under `vortexmc/ui/js/layouts/critlayout/`. Layouts 02 to 06 import that kit and change only what their screenshots differ in. They may run in parallel worktrees, but all edit the same registration files (`registry.js`, `config.py`, `preboot.js`, `en.json`), so merge them one at a time and rebase before each.
