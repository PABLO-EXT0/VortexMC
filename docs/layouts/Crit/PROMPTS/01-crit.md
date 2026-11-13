# Prompt 01: Crit layout, Step 2 build (paste into a new session)

Read `docs/layouts/Crit/PROMPTS/SHARED.md` first and follow it exactly, then read `docs/layouts/Crit/PLAN.md` end to end (Revision 2 and sections 9b/9c supersede anything older). **The plan is approved and every question in it is answered; do not re-plan and do not re-ask.** If something is not covered, ask; never guess.

Build the **Crit layout** (`id: critlayout`, name "Crit layout"), Crit Launcher's default theme (`data-style="default"`). References: all 22 images in `docs/layouts/Crit/Reference/` (view every one first; the screenshots are the spec). Crit source: unzip `docs/layouts/Crit/Reference/crit-launcher-main.zip` to `/tmp/crit-src`, outside the repo.

Order (one commit each, run the full suite and `tests/perf_budget.py` before each commit, `graphify update .` after code changes if `graphify-out/` exists):
1. Registration (registry, `core/config.py`, `preboot.js`, `index.dev.html`, `en.json`), shell: 80 px rail, 62 px header with arrows and account chip, VortexMC header tools, pattern background; Home with the Launch bar, instance dropdown, changelog card and the Mojang Home background (resized, per SHARED).
2. Instances: list and grid views, Create instance, Import, ⋮ menu (Rename, Change icon, View addons, Open console, Open game folder, Delete), Console / Screenshots / View addons (+ version switch) modals, and the VortexMC-only items as extra ⋮ modals.
3. Global backend and UI: instance Rename and Change icon (bridge methods + tests, shown in the VortexMC layout's cards/menu too), original block icon set.
4. Addons (Discover) with instance picker, type select, source toggle, search, card grid.
5. Skins and Capes: port the library bridge methods from `crit_launcher/skins`, build the shared skins module, mount it in Crit (rail item) and in the VortexMC layout (still under Accounts, `#/skin`).
6. Servers (Horizon dedicated servers), Accounts and Add account modals, Settings modal (General, Personalization, Themes, Credits, then Downloads, Storage, Security, Updates).
7. `tools/critlayout_qa.py` (side by side per screenshot at its own size, plus 900/1100/1400, dark/light, Lite), `docs/layouts/Crit/FIDELITY.md`, `ASSETS.md`, Crit's MIT notice in `THIRD_PARTY_LICENSES`, `tests/test_critlayout.py` and the updated layout/registry/fallback tests, golden test (every route in `UI_INVENTORY.md` section 1 and every settings control key reachable).

Build the shared kit under `vortexmc/ui/js/layouts/critlayout/` so layouts 02-06 can reuse it. Final report per SHARED.md.
