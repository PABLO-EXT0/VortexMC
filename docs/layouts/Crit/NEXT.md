# Crit layout: what is missing (hand-off for the next session)

Read `PROMPTS/SHARED.md` and `PLAN.md` first, then paste `PROMPTS/01c-crit-finish.md`. `git log --oneline` shows what exists.

## Built
Shell, Home, Instances, New instance, Import, the instance modals, rename and icons (global), Addons, Settings and Accounts modals, Servers title, the golden test, FIDELITY.md, and **Skins and Capes (plan step 5, tested by the owner)**:
- Backend: `services/skin_catalog.py` (LabyMod and Critical catalogs, capes list, textures; cached, hosts checked), `services/saved_skins.py`, `api_skins.py` (`skin_catalog`, `skin_capes`, `skin_texture`, `list_saved_skins`, `save_skin`, `delete_saved_skin`, `set_offline_cape`), `laby.net` on the host list. Tests: `tests/test_skin_catalog.py` (fake server), cape cases in `test_local_skins.py`, `test_offline_skin_server.py`, `test_horizon_skins.py`.
- UI: shared `components/skinlib.js` + `css/skinlib.css`, mounted in Crit (`layouts/critlayout/skins.js`) and under VortexMC's `#/skin` (`pages/skin.js`, which lost its old cape card; the library's Capes tab replaces it). Mock: `mock_skins.js`.
- Offline profiles: skin and cape reach Horizon (`HORIZON_OFFLINE_SKIN*`, `HORIZON_OFFLINE_CAPE`) and Java (authlib-injector + `offline_skin_server.py`). Lessons: Minecraft caches a texture by the last part of its URL, so every served picture has its own content-hash name; a cape alone is a look (`look()` returns it with an empty skin).
- Microsoft accounts see their own capes (Equip); Ely.by profiles get no library (their skin is changed on ely.by).

## Not built (plan steps 2 to 7; `PROMPTS/01c-crit-finish.md` has the order)
2. **Add account modal** (`AddAccount2.png`): Ely.by, Microsoft (plain grey glyph), Offline, over the Accounts modal, using VortexMC's sign-in logic.
3. **Settings modal pages** (`Settings.png`, `ThemesLeather.png`): General, Personalization, Themes (layout cards, accent row), Credits (add Crit's MIT credit), then Downloads, Storage, Security, Updates. Today the modal holds VortexMC's eleven sections unchanged. Every settings control key must stay reachable.
4. **Servers page** (`Servers.png`): dashed empty card and New over VortexMC's Horizon dedicated servers; keep the Horizon runtime reachable.
5. **Home pieces**: stats, servers, status, Horizon, the health badge and the quick-launch row have no place on Home (the Changelog card is alone by the owner's request). Ask once where they live, then build.
6. **Addons gaps**: source toggle beside the kind switch, a Search button, "With dependencies" if the install flow can offer it separately.
7. **QA and docs**: `tools/critlayout_qa.py` has entries for skins, capes and my-skins already; add Add account, Settings pages, Servers. Review side-by-sides at each shot's size plus 900/1100/1400, dark/light, Lite. Update FIDELITY.md. Layouts 02 to 06 (`PROMPTS/02-leather.md` to `06-modrinth.md`) may start once steps 1 to 4 are merged; they reuse `vortexmc/ui/js/layouts/critlayout/` (`kit.js`, `modals.js`, `modalroutes.js`).

## Known gaps and risks
- **Skins not verified:** the live laby.net and GitHub catalogs (tests use `tests/fakeserver.py`); the Java cape and Horizon cape were seen by the owner only on their machine; light theme, Lite and the width sweeps for the Skins screens; hover and focus states.
- **Settings "Importing a module script failed"** was reported once in the real app, not reproducible headless; likely a stale bundle. The Settings route is loaded with the shell. If it returns after a restart, test in WebKit (this machine lacks its libraries).
- **Full-suite baseline.** Failing before this work: `test_design[splash.css]`, `test_motion::every_infinite_animation` (splash), `test_hero_browser::test_splash_off_by_default...`, `test_menu_in_dialog_browser` (1400), `test_microsoft_flows`, `test_microsoft`, `test_glass`, `test_alive`, `test_secrets`, `test_horizon_native_*`, `test_horizon_mods`, `test_horizon_channels` (native builds / disk space), `test_app_api` (2). Flaky under load: palette, overflow, motion exit/`test_motion_browser`, `perf_budget` (once). The suite takes about 25 minutes serially (no xdist). Compare with a clean `git worktree` of `61606b4` at the end.
- **Not verified:** other operating systems, WebKit rendering, the real 3D player on Home (the QA mock has none).
- **Differences by design**: `text-3` is `#848b95`; instance looks are kept per layout (`<layout>_<id>`); a custom instance icon is one upload per instance; `docs/layouts/` is gitignored, add docs with `git add -f`.
- **Test habit:** new bridge methods need `mock*.js` entries (a test enforces), `mock.js` must stay under 400 lines (put mocks in their own file), every i18n key used must exist and every key must be used (no dynamic keys), CSS reads tokens only (`--status-warning`, not `--warn`).
