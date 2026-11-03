# VortexMC STATE (after M5, owner gate deferred to M13)

## Done
- M0 shell/bridge/tasks/tests. M1 Appearance. M2 Mojang + downloader + Java manager + vanilla instances + launch + live console. M3 Horizon (page, `horizon` instance type, native launch, server). M4 account switcher + accounts page; Microsoft sign-in on and optional; the owner gate is OFF (`owner_gate_enabled()`, env `VORTEX_OWNER_GATE=1`, mock `?mock=1&gate`), so a missing or failed sign-in starts the game unauthenticated.
- M5: Fabric/Quilt/Forge/NeoForge. New-instance dialog has a loader + build picker; instance page has a "Mod loader" card (switch build or loader, "None" = vanilla, config zip backup first). Instances store `loader` + `loader_version` ("" = vanilla; old instances lack the keys).

## Run / test
- `python -m vortexmc [--debug] [--home PATH]`; `pytest` (node for JS checks; JDK for launch/loader tests, skipped if absent).
- UI-only: serve `vortexmc/ui`, open `/?mock=1` (js/mock.js must implement every Api method; a test enforces it).

## Conventions
- Bridge: every Api method is `@bridge` -> `{ok,data}|{ok:false,error:{code,message,details}}`; JS `api.x()` unwraps/throws ApiError. State only in `_` attrs; methods in mixins (`api_appearance|accounts|game|horizon|loaders.py`). Tests require each method be called from UI JS and vice versa (regex `api.name(`; not in comments).
- Long work: `ctx.tasks.start(name, fn(task))`; JS gets `task` events (`store.tasks[id]`). Python->JS: `ctx.bus.emit` -> JS `on(name, fn)`. Game events: `game` -> `store.games`, `console` (batched, seq restarts per launch).
- Services are built once in `services/game.py` (`Api._game`). Blocking calls run in bridge/task threads; async only inside `Downloader` via `core/aioloop.py`.
- Downloads: `Downloader.run(items, task, label, span, thorough)`, serialized; size check on launch, hash when `thorough` (M9 repair). Metadata paths go through `fsutil.inside`. Version JSON stored byte-exact.
- Disk: `shared/{versions,libraries,assets,loaders}`, `runtimes/`, `instances/<id>/{instance.json,minecraft/,backups/}`, `accounts.json`, `tokens.json`, `skins/`, `cache/loaders/*.json` (1h TTL, stale copy offline).
- Launch: exact Java major only. `-Xmx` always explicit. Placeholders incl. `${library_directory}`, `${classpath_separator}`; `${version_name}` stays the vanilla id (Forge's ignoreList names `<mc>.jar`). Mojang log config stays on the command line.
- Loaders (`loader_meta` lists, `loader_install` profile fetch/installer, `loaders` store+merge+switch, `config_backup`): Fabric/Quilt = download profile JSON (`/versions/loader/<mc>/<v>/profile/json`) into `shared/loaders/<loader>/<mc>-<v>.json`; libraries come from its maven URLs. Forge/NeoForge = official installer jar (sha1 sidecar checked if served) run headless in a scratch `work/` folder seeded with vanilla json+jar+`launcher_profiles.json`, then its libraries are merged into `shared/libraries` and its version JSON saved the same way. Launch merges profile onto vanilla (`merge_meta`: child libs/mainClass win, jvm/game args concatenate, dedupe by group:artifact[:classifier]). Libraries with an explicit `url: ""` are installer-made: classpath only, launch fails with a "switch the loader again" message if missing. Install happens at switch time (task) or lazily at launch; an installed profile needs no network. Switch changes the instance only after install succeeds.
- Horizon: follows upstream `docs/api/launch.md` + `launch-guide.md` (Launch API 0.1). Builds: `nightly` of horizon-rust/horizon, Ed25519-signed, key in `horizon_release.RELEASE_KEYS`, unsigned refused. Pins and options come from `--launch-api`; `--check` before each start; session JSON only over stdin; server = `horizon-server`. Horizon instances have no loader (M6 must hide Modrinth/CurseForge mods for `type: horizon`).
- Accounts: `accounts.json` display only; `tokenvault` keychain else 0600 file; `Sessions` owns login/refresh/`game_auth`/`owner_launch`. Owner gate must be on from M13, before any public release. Vanilla needs no owner. Version JSON for Horizon is always the build's pinned one.
- Routes: `nav:false` + `parent` for pages without a tab. New appearance setting needs DEFAULTS+SCHEMA+boot_query+preboot+mock. `replaceChildren` prints null (use spread). Files under ~400 lines (test). Secrets: env > .env > config.local.json.

## File map
vortexmc/{main,api,api_appearance,api_accounts,api_game,api_horizon,api_loaders,api_util}.py; core/{paths,config,secrets,events,tasks,logging_setup,context,osutil,uiserver,errors,aioloop,fsutil}.py
services/{appearance,msa,sessions,tokenvault,skins,net,downloader,mojang,mojang_rules,java,java_detect,accounts,instances,launch,gameproc,logparse,game,ed25519,horizon*,loader_meta,loader_install,loaders,config_backup}.py
ui/js: app,api,mock,store,router,routes,presets,theme,preboot; components/{...,play,horizon,loaderpicker}; pages/{home,instances,instance,discover,accounts,skin,settings,horizon}; pages/instance/{settings,console,horizon,loader}; pages/instances/new.js; pages/settings/*; css/*
tests/: conftest, fakeserver, fakehorizon, fakemsa + test_{paths_config,secrets,events_tasks,api,ui_wiring,js_store,appearance,downloader,mojang,logparse,accounts_instances,java,launch,horizon,microsoft,loaders}

## Known gaps / untested
- No real Mojang/Adoptium/Horizon/Microsoft run (sandbox blocks them); flows use a local fake server with a real JVM. pywebview/WebView2/Cocoa/GTK never run (UI checked in Chromium + mock). Pre-1.13 formats rest on unit tests.
- Loaders: NO real Fabric/Quilt/Forge/NeoForge download or installer run. Verified from docs: Fabric meta endpoints, Quilt `loader.version` + profile path, NeoForge `maven-metadata.xml` + version scheme + `--install-client` + `{ROOT}/versions/<id>/<id>.json`. NOT verified (host blocked, written from memory): Fabric `loader.stable`, Forge `maven-metadata.xml`/`promotions_slim.json`/`--installClient <dir>`/installer URL, NeoForge `net/neoforged/forge` 1.20.1 list, whether the installer flag takes the dir argument, `.sha1` sidecars. First real Forge/NeoForge install is the thing to test. Each loader install re-downloads vanilla libraries into the scratch folder (merged after). Old Forge (<1.6) not considered. Mods are not checked against the loader (M7).
- Microsoft/Horizon gaps unchanged: no real sign-in; no real Horizon release/prepare/client run; keychains untested (PyInstaller hidden imports M12); `--accessToken` is in argv as Mojang requires; closing the launcher loses the console of a running game; Alpine/musl Java and Linux arm64 natives not handled; memory not checked against RAM.

## Next: M6
Modrinth + CurseForge Discover, install with dependency resolution (read `loader`/`mc_version` from instances; hide for `type: horizon`). Ask Pablo for the CurseForge API key at the start. M13: remove the owner gate switch (gate on), test real sign-in.
