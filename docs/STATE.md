# VortexMC STATE (after M6 + fix pass; Microsoft login OFF until M13)

## Done
- M0 shell/bridge/tasks/tests. M1 Appearance. M2 Mojang + downloader + Java + vanilla instances + launch + live console. M3 Horizon (page, `horizon` instance type, native launch, server). M4 account switcher + accounts page (offline profiles; Microsoft code built but switched off, see Flag). M5 Fabric/Quilt/Forge/NeoForge (instances store `loader` + `loader_version`, "" = vanilla).
- Fix pass: flag below; `tests/test_imports.py` (every module imports, api*.py imports resolve, offline start loads no MS module); Discover Versions modal/filters/no-bridge state fixed.
- M13: Glass Dark / Glass Light themes (`ui.theme` glass-dark|glass-light), `ui.glass_intensity` 0-100 (blur + opacity, default 60), `ui.reduced_transparency` (solid surfaces in every theme; also follows OS `prefers-reduced-transparency`). Files: css/glass.css (shared surface rules), css/themes/glass-{dark,light}.css (tokens + ambient scene), glass tokens in tokens.css. Surfaces: sidebar, topbar, `.card` (not `.content-card`/repeated items), `.dialog`, `.glass`; popovers stay solid, nested cards solid. Text 4.5:1 over any backdrop at max intensity (tests/test_glass.py parses the real CSS). Settings: slider under Theme (glass themes only), toggle under Layout. Theme export carries `glass_intensity`, never `reduced_transparency`. Mock: `?mock=1&theme=glass-dark&glass=40&transparency=reduced`.
- M6: Discover (`#/discover?instance=<id>&kind=`) searches Modrinth + CurseForge (mods, modpacks, shaders, resource packs, data packs), installs with required dependencies, version picker, "Add content" button on the instance page. Modpacks are browse-only until M8.

## Run / test
- `python -m vortexmc [--debug] [--home PATH]`; `pytest` (node for JS checks; JDK for launch/loader tests, skipped if absent).
- UI-only: serve `vortexmc/ui`, open `/?mock=1` (js/mock.js must implement every Api method; a test enforces it; mock content lives in js/mock_content.js; mock state resets on reload).

## Flag: Microsoft login
- One switch: `core.config.microsoft_login_enabled()` (env `VORTEX_MS_LOGIN`, else `.env`, else `microsoft_login_enabled` in config.local.json; default off). api.py, game.py, sessions.py import it from there; AppContext calls `set_flag_dirs`.
- Off: `GameServices` builds `OfflineSessions`/`OfflineSkins` (`services/sessions_offline.py`); msa, sessions, skins, tokenvault, keyring are never imported; no client ID, token or network. Horizon owner gate is off with it. Accounts page shows offline profiles + "Microsoft sign-in is coming in a later update." On: `_microsoft()` in game.py lazy-imports the full stack. Mock: `?mock=1&msa`.

## Conventions
- Bridge: every Api method is `@bridge` -> `{ok,data}|{ok:false,error:{code,message,details}}`; JS `api.x()` throws ApiError. State in `_` attrs; methods in mixins (`api_appearance|accounts|game|horizon|loaders|content.py`). Tests require each method be called from UI JS (`api.name(`) and vice versa.
- Long work: `ctx.tasks.start(name, fn(task))`; JS `store.tasks[id]`, `components/waittask.js` awaits one. Python->JS: `ctx.bus.emit` -> `on(name, fn)`.
- Services built once in `services/game.py` (`Api._game`; `.content` is built after the launcher). Downloads: `Downloader.run(items, task, label, span, thorough)`, serialized. Metadata paths go through `fsutil.inside`.
- Disk: `shared/{versions,libraries,assets,loaders}`, `runtimes/`, `instances/<id>/{instance.json,content.json,minecraft/,backups/}`, `cache/vortex.sqlite` (table `api_cache`), `cache/loaders/*.json`, `tmp/content-*` (staging, removed after).
- Launch/loaders/Horizon/accounts: unchanged from M5 (see code docstrings: launch.py, loaders.py, horizon*.py, sessions.py). Horizon instances have no loader and no Modrinth/CurseForge content (backend refuses; UI hides them from the "Install to" list).
- Content: `webapi.WebApi` (UA, cached GET with stale fallback, 429 retry once, rate-limit headers, no redirects) -> `modrinth.py`/`curseforge.py` normalize to hit/version dicts (shapes in `content_types.py`) -> `content_plan.Planner` (pick_best: release > beta > alpha, preferred loader, newest; Quilt accepts Fabric builds on Modrinth; required deps only, depth 8, 40 items; problems are `blocking` or `warning`, warnings need `force`) -> `content.Content.install` (re-plans from ids, downloads to staging with sha1, then moves in, replaces older file of same project, writes `content.json`). UI never sends URLs. Files must be .jar/.zip from modrinth.com/forgecdn.net/curseforge.com over https. `content.json` maps `path -> {source, project_id, version_id, title, kind, version, role: main|dependency, sha1, loader, mc_version, installed}`: M7/M8 build on it.
- Routes: `nav:false` + `parent`. New appearance setting needs DEFAULTS+SCHEMA+boot_query+preboot+mock (+ theme export list if it is part of a theme). `replaceChildren` prints null. Files under ~400 lines (test). Secrets: env > .env > config.local.json.

## File map
vortexmc/{main,api,api_*}.py; core/*; services/{...M5..., sessions_offline, apicache,webapi,modrinth,curseforge,content,content_plan,content_store,content_types}.py
ui/js: app,api,mock,mock_content,store,router,routes,presets,theme,preboot; components/{...,contentcard,waittask}; pages/discover.js + pages/discover/{filters,install,versions}.js; css/discover.css
tests/: M5 files + contentfx, test_content_rules, test_content_install
## Known gaps / untested
- No real Mojang/Adoptium/Horizon/Microsoft/Fabric/Quilt/Forge/NeoForge run (see M5 notes, unchanged). pywebview never run; UI checked in headless Chrome + mock.
- Modrinth/CurseForge: NO real request (sandbox blocks both); everything runs against a fake server. Verified from docs: Modrinth search params/facets/hits, version + dependency schema, tag/category; CurseForge base URL, `x-api-key`, search params, ids, enums (loader types, relation types, hash algo, sort fields). NOT verified: CurseForge `categories` response with `classId` (slug/isClass/id), `gameVersions` carrying loader names ("Fabric"), `downloadUrl` null when distribution is off, forgecdn host names, Modrinth `categories:datapack` for data packs, CurseForge rate limits.
- Quilt on CurseForge asks for Quilt builds only. Compatibility of CurseForge hits uses exact (version, loader) pairs; Modrinth hits use version and loader lists separately. No pagination past CurseForge's 10,000 cap. Lists are paged (Load more).
- User-Agent is `VortexMC/<version>`; add the repo URL before release (Modrinth wants an identifying UA). CurseForge key needs approval from CurseForge.
- Fix pass: pywebview/Firefox never run. Discover "page scrolled under header" not reproduced in Chrome; hardened, confirm in Firefox.
- M13 untested: real pywebview/WebView2/WebKitGTK glass rendering, a real photo as background under glass (contrast is guaranteed by math, not seen), Firefox. Glass default alpha range is 80-94% so text stays readable on any image; clearer glass needs a per-theme backdrop guarantee (M14).
- Data packs need an existing world (minimal world list; M11 does worlds). Cross-source duplicates are not detected (M7).
## Next: M14 (design system + component library, then M15 motion), then M7
M7 = Mod manager (toggle, update-all with rollback, version switcher, duplicate/dependency/wrong-loader warnings) on top of `content.json`. M13: re-enable Microsoft login (needs Azure client ID), then security audit (remove the flag, owner gate on).
