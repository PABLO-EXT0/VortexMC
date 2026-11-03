# VortexMC STATE (after M4, sign-in deferred to M13)

## Done
- M0: pywebview window, thin bridge, UI shell, config/paths/logging/secrets/events/tasks, tests.
- M1: full Appearance in Settings (themes, accent, layout, tabs, density, font, background).
- M3: Horizon page (one-click signed nightly + pinned Minecraft + prepare, builds, limits, dedicated server), `horizon` instance type (build picker, .hmod list), native launch with live console.
- M2: Mojang manifest + version JSON, async downloader, Java manager (detect + Temurin install), vanilla instances (create/edit/delete, per-instance memory/size/Java/JVM args, playtime), offline profiles, launch with live console (filter, search, follow, export), stop, crash state.

- M4: top-bar account switcher, accounts page. Microsoft sign-in, renewal, online launch, owner gate and skins are built and tested on a fake server, but OFF (`microsoft_login_enabled()`, env `VORTEX_MICROSOFT_LOGIN=1`; UI reads `info.features.microsoft_login`; mock: `?mock=1&msa`).

## Run / test
- `python -m vortexmc [--debug] [--home PATH]`; `pytest` (node for JS checks; JDK for launch tests, skipped if absent).
- UI-only: serve `vortexmc/ui`, open `/?mock=1` (js/mock.js must implement every Api method; a test enforces it).

## Conventions
- Bridge: every Api method is `@bridge` -> `{ok,data}|{ok:false,error:{code,message,details}}`; JS `api.x()` unwraps/throws ApiError. State only in `_` attrs; methods in mixins (`api_appearance.py`, `api_game.py`). Tests require each method be called from UI JS and vice versa (regex `api.name(`; not in comments).
- Long work: `ctx.tasks.start(name, fn(task))`; JS gets `task` events. Python->JS: `ctx.bus.emit` -> JS `on(name, fn)`. Game events: `game` (state) -> `store.games`, `console` (batched lines, seq restarts at 1 per launch).
- Services are built once in `services/game.py` (`Api._game`). Blocking calls run in bridge/task threads; async only inside `Downloader` via `core/aioloop.py`.
- Downloads: `Downloader.run(items, task, label, span, thorough)`; runs are serialized; size check on launch, hash when `thorough` (M9 repair). Paths from metadata go through `fsutil.inside`. Version JSON stored byte-exact so its sha1 keeps matching.
- Disk: `shared/{versions,libraries,assets}`, `runtimes/temurin-<major>-<arch>/`, `instances/<id>/{instance.json,minecraft/}`, `accounts.json`, `tokens.json` (no keychain), `skins/` (texture cache).
- Launch: exact Java major only (managed, then system). `default-user-jvm` args apply unless the instance sets JVM args. `-Xmx` always explicit. Rule `versionRange`: min inclusive, max exclusive.
- Game stdout is log4j XML (`LegacyXMLLayout`) plus plain text: `services/logparse.py`. Mojang's log config must stay on the command line (log4shell patches live there).
- Horizon: follows upstream `docs/api/launch.md` + `launch-guide.md` (Launch API 0.1, experimental). Builds: `nightly` release of horizon-rust/horizon (repo moved from ludovic111), Ed25519 over `horizon release nightly\n`+SHA256SUMS, key in `horizon_release.RELEASE_KEYS`, unsigned refused. Pins (`minecraft`, `java_major`) and options come from `--launch-api`; pass only listed options. `--check` before each start. Offline name goes in `horizon-player.txt` (`--name` is not a promised option). Session JSON only over stdin. Server = `horizon-server` CLI (stable API).
- Accounts: `accounts.json` = display only, no secrets (`Accounts`). `tokenvault` = keychain (chunked 1000 chars) else 0600 `tokens.json`; holds refresh token, Minecraft token, xuid, `owns`. `Sessions`: login task, `fresh` (saves rotated refresh token first), `game_auth`, `owner_launch`, `publish` -> `accounts` event -> `store.accounts`. `login` event ends the dialog. Mask tokens with `session.secrets`.
- Owner gate (active only with sign-in on; M13 must have it on before any public release; upstream `docs/microsoft-account.md`): Horizon install, prepare and Play need an account whose vault `owns` is true. Play asks again each time, active account first; no network or dead sign-in: last answer stands, game starts without a session; a fresh "doesn't own" blocks. Offline names play behind an owner. Vanilla needs no owner (SPEC offline profiles); no-entitlement accounts with a profile may play vanilla (Game Pass docs disagree). Version JSON: always the build's pinned one from `research-lock.json` (`minecraft.manifest_sha1`, piston-meta packages URL), saved as `horizon/minecraft/26.3-<sha1>.json`, never Mojang's newest: republished JSONs are refused by builds that predate them. Shares shared/ cache with vanilla. Disk adds `horizon/{builds,prepared}/<id>/`, `horizon/minecraft/`, `horizon/server-jars/`, `horizon/server/`.
- Routes: `nav:false` + `parent` for pages without a tab. Appearance rules unchanged: `theme.js` preview/commit/adopt; new setting needs DEFAULTS+SCHEMA+boot_query+preboot+mock. `replaceChildren` prints null. Files under ~400 lines (test). Secrets: env > .env > config.local.json.

## File map
vortexmc/{main,api,api_appearance,api_accounts,api_game,api_horizon,api_util}.py; core/{paths,config,secrets,events,tasks,logging_setup,context,osutil,uiserver,errors,aioloop,fsutil}.py
services/{appearance,msa,sessions,tokenvault,skins,net,downloader,mojang,mojang_rules,java,java_detect,accounts,instances,launch,gameproc,logparse,game,ed25519,horizon,horizon_release,horizon_prepare,horizon_server}.py
ui/: css/{tokens,base,components,settings,game,accounts}.css, themes/; js/{app,api,mock,store,router,routes,presets,theme,preboot}.js; components/{login,skinhead,skinviewer,accountmenu,dom,icons,states,toast,sidebar,tasks,controls,dialog,play,horizon}.js; pages/{home,instances,instance,discover,accounts,skin,settings,horizon}.js; pages/settings/{theme,layout,background,java}.js; pages/instance/{settings,console,horizon}.js; pages/instances/new.js; pages/horizon/server.js
tests/: conftest, fakeserver + paths/config, secrets, events/tasks, api, ui_wiring, js_store, appearance, downloader, mojang, logparse, accounts_instances, java, launch, horizon + fakehorizon, microsoft + fakemsa

## Known gaps / untested
- NOT run against real Mojang/Adoptium downloads or the real game: the build sandbox blocks those hosts. Formats were read from live 26.4-snapshot-7, the manifest, client-1.21.2.xml and Adoptium; flow tested on a local fake server with a real JVM and a fake game jar. Pre-1.13 paths (`minecraftArguments`, natives extraction, virtual assets) rest on documented format and unit tests, no real old JSON was seen. pywebview run of the M2 pages not done (Chromium + mock only); WebView2, Cocoa, GTK still never run. Windows/macOS branches not executed.
- Horizon: NO real game run or real release download (github.com releases blocked). Real `horizon-prepare` and `horizon-server` built from source confirmed `--launch-api`, `--check`, `{"error"}`, init, config set, status, stop; no real prepare (no Java 25 + game files) and `horizon-client` never built. Each build keeps its own ~1 GB prepared folder; old builds stay until removed. macOS starts the bare binary (no Dock name/icon). SPEC's "offline-only" and "WASM mods" are stale upstream.
- Microsoft: NO real sign-in run (no approved client ID here); endpoints from Microsoft docs, wiki.vg mirror and Horizon's launcher, flow tested on a local fake. Entitlement signatures not verified. Real keychains untested (fake ring only); PyInstaller will need keyring backend hidden imports (M12). `--accessToken` sits in argv for Java as Mojang requires; Horizon uses stdin. Release builds must ship a client ID (M12). Closing the launcher leaves the game running but its console is lost. Alpine/musl Java not handled. Linux arm64: Mojang natives depend on version. Memory setting is not checked against installed RAM.

## Next: M5
Loaders (Fabric, Quilt, Forge, NeoForge) + switchable loader version. M6 must hide Modrinth/CurseForge mods for `type: horizon`. M13: remove the switch, test real sign-in.
