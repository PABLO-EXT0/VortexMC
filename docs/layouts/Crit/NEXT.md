# Crit layout: what is missing (hand-off for the next session)

Read `PROMPTS/SHARED.md` and `PLAN.md` first, then paste `PROMPTS/01c-crit-finish.md`. `git log --oneline` shows what exists.

## Built
Shell, Home, Instances, New instance, Import, the instance modals, rename and icons (global), Addons, Settings and Accounts modals, Servers title, the golden test, FIDELITY.md, and **Skins and Capes (plan step 5, tested by the owner)**:
- Backend: `services/skin_catalog.py` (LabyMod and Critical catalogs, capes list, textures; cached, hosts checked), `services/saved_skins.py`, `api_skins.py` (`skin_catalog`, `skin_capes`, `skin_texture`, `list_saved_skins`, `save_skin`, `delete_saved_skin`, `set_offline_cape`), `laby.net` on the host list. Tests: `tests/test_skin_catalog.py` (fake server), cape cases in `test_local_skins.py`, `test_offline_skin_server.py`, `test_horizon_skins.py`.
- UI: shared `components/skinlib.js` + `css/skinlib.css`, mounted in Crit (`layouts/critlayout/skins.js`) and under VortexMC's `#/skin` (`pages/skin.js`, which lost its old cape card; the library's Capes tab replaces it). Mock: `mock_skins.js`.
- Offline profiles: skin and cape reach Horizon (`HORIZON_OFFLINE_SKIN*`, `HORIZON_OFFLINE_CAPE`) and Java (authlib-injector + `offline_skin_server.py`). Lessons: Minecraft caches a texture by the last part of its URL, so every served picture has its own content-hash name; a cape alone is a look (`look()` returns it with an empty skin).
- Microsoft accounts see their own capes (Equip); Ely.by profiles get no library (their skin is changed on ely.by).

## Also built since (steps 2 to 4 and 6)
- Accounts list and Add account chooser (`critlayout/accounts.js`), Servers page (`servers.js`) and Horizon as its own rail item, Settings pages (`settings_groups.js`: `settings.js` takes an optional regrouping), Addons source switch and Search button (`addons.js`).

## Not built
- **Step 5 (Home pieces) is skipped by the owner:** Home stays the Changelog alone.
- **"With dependencies" button on Addons:** the bridge cannot install without dependencies; needs a new bridge method (ask the owner).
- Theme cards with thumbnails and Crit's round accent swatches (Settings > Themes uses VortexMC's controls).
- Width (900/1100/1400), light and Lite sweeps of the new screens were not reviewed by eye; `tools/critlayout_qa.py` writes them to `ui_qa_out/critlayout/`.
- **Full suite at the end of steps 2 to 6:** every failure also fails on a clean `61606b4` worktree (splash, alive, glass, motion, secrets, microsoft, app_api, horizon native/mods/channels, menu_in_dialog[1400]); `test_menu_in_dialog_browser[900]` failed once under load and passes alone. `tests/perf_budget.py` crashes on this machine on the baseline too (a `None` in its median), so it was not run.

## Known gaps and risks
- **Skins not verified:** the live laby.net and GitHub catalogs (tests use `tests/fakeserver.py`); the Java cape and Horizon cape were seen by the owner only on their machine; light theme, Lite and the width sweeps for the Skins screens; hover and focus states.
- **Settings "Importing a module script failed"** was reported once in the real app, not reproducible headless; likely a stale bundle. The Settings route is loaded with the shell. If it returns after a restart, test in WebKit (this machine lacks its libraries).
- **Full-suite baseline.** Failing before this work: `test_design[splash.css]`, `test_motion::every_infinite_animation` (splash), `test_hero_browser::test_splash_off_by_default...`, `test_menu_in_dialog_browser` (1400), `test_microsoft_flows`, `test_microsoft`, `test_glass`, `test_alive`, `test_secrets`, `test_horizon_native_*`, `test_horizon_mods`, `test_horizon_channels` (native builds / disk space), `test_app_api` (2). Flaky under load: palette, overflow, motion exit/`test_motion_browser`, `perf_budget` (once). The suite takes about 25 minutes serially (no xdist). Compare with a clean `git worktree` of `61606b4` at the end.
- **Not verified:** other operating systems, WebKit rendering, the real 3D player on Home (the QA mock has none).
- **Differences by design**: `text-3` is `#848b95`; instance looks are kept per layout (`<layout>_<id>`); a custom instance icon is one upload per instance; `docs/layouts/` is gitignored, add docs with `git add -f`.
- **Test habit:** new bridge methods need `mock*.js` entries (a test enforces), `mock.js` must stay under 400 lines (put mocks in their own file), every i18n key used must exist and every key must be used (no dynamic keys), CSS reads tokens only (`--status-warning`, not `--warn`).
