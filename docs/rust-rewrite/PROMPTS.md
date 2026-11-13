# Rust rewrite: prompts

Run one phase per session, in the order in [PLAN.md](PLAN.md). Paste the **Shared preamble** first, then the phase prompt. Set the model as shown on each phase.

| Phase | Model | Phase | Model |
|---|---|---|---|
| 0 Ledger and parity harness | **Opus** | 7 Health, perf, repair, crash | **Sonnet** (+ Opus review) |
| 1 vx-core | **Opus** | 8 Import | **Opus** (gate, archives) + **Sonnet** (formats) |
| 2 Shell and bridge shim | **Opus** | 9 Horizon | **Opus** |
| 3 Net and downloads | **Opus** | 10 Home, updater, appearance API | **Sonnet** (+ Opus for updater) |
| 4a Accounts and auth | **Opus** | 11 UI build and browser tests | **Sonnet** |
| 4b Versions, Java, launch | **Opus** | 12 Packaging and CI | **Sonnet** (+ Opus review) |
| 5 Instances, loaders, worlds, media | **Sonnet** (+ Opus review) | 13 Parity audit and cutover | **Opus** |
| 6 Content and modpacks | **Sonnet** (+ Opus for plan resolution) | Review gate (any phase) | **Opus** |

---

## Shared preamble (paste before every phase)

```
You are porting VortexMC (a Minecraft launcher) from Python to Rust. Read docs/rust-rewrite/PLAN.md first.

Non-negotiable rules:
1. NO FEATURE LOSS. Every bridge method, config key, event, route, file format, setting, theme, layout, font, preset and
   behaviour in the Python version must exist in Rust with the same name and observable behaviour. The Feature Ledger
   (docs/rust-rewrite/ledger/*.json) is the checklist: only mark a row `done` when code and a test exist, `verified`
   when the test passes in CI. Never delete or weaken a ledger row. If you believe a row is obsolete, mark it
   `disputed` with a reason and stop; a human decides.
2. THE UI IS NOT REWRITTEN. Do not edit vortexmc/ui (except where a phase explicitly says so). The Rust backend must
   look identical to it: same method names, same argument order, same {ok,data} / {ok:false,error:{code,message,details}}
   envelope, same __vx_emit event names and payload shapes.
3. ON-DISK FORMATS ARE FROZEN. Read and write exactly what Python reads and writes (paths, JSON keys, key spellings,
   defaults, migrations, keyring service/account names). A data dir written by Python must open in Rust and the reverse.
4. SECURITY BEHAVIOUR IS A FEATURE. Port every check: HTTPS-only host allowlist, hash verification, path and archive
   safety, redaction of logs/exports, keyring storage, Ed25519 update signatures, consent prompts, audit log.
   Never relax one to make a test pass.
5. THE PYTHON TESTS ARE THE SPEC. For each Python test in your scope, port it to Rust (or to a backend-agnostic
   harness) with the same fixtures (tests/*fx.py, tests/golden, tests/fake*.py). Do not drop a test; if one cannot
   apply, record `N/A: <reason>` in the ledger for review.
6. Keep changes inside your phase's crates/files. Do not refactor other crates. No new dependencies unless needed;
   justify each in the PR description.
7. Before finishing: cargo fmt, cargo clippy -D warnings, cargo test (workspace), cargo xtask ledger check (after
   phase 0). Report: ledger rows moved, tests ported, anything skipped, any parity doubt.
8. Commit in small steps. Do not add Claude co-author trailers or "Generated with Claude Code" lines.
```

---

## Phase 0: Ledger and parity harness  (Opus)

```
Goal: make "nothing lost" machine-checkable before any Rust exists.

Build, in a new Cargo workspace at the repo root (crate `xtask` and `vx-ledger`) plus Python helper scripts under
tools/rust_ledger/:

1. Ledger generator (Python, run against the current tree) that writes docs/rust-rewrite/ledger/{api,event,config,
   route,http,file_format,external,platform,layout_theme_font,test,doc}.json. Rows: {id, kind, source:"file:line",
   signature/shape, status:"todo", rust_path:null, test:null, notes}.
   - api: every @bridge method in vortexmc/api*.py (name, positional args, defaults, return shape inferred from tests).
     Expect ~330. Include the pywebview-visible name exactly.
   - event: every push_event / emit name and payload keys (grep vortexmc/ and ui/js/api.js `on(` listeners).
   - config: walk core/config.py DEFAULTS+SCHEMA, appearance_schema.py (THEME_RULES, PRESET_RULES, RETIRED, limits),
     config_rules.py (THEMES, FONTS, COLOR_KEYS, ONBOARDING_STEPS, LOCKED_TABS), config_migrate.py (every version step).
     One row per key with type, range, default.
   - route/layout/theme/font: from ui/js/routes.js, pages/*, layouts/registry.js, css/themes/*.css.
   - http: every route and check in core/uiserver.py (Host check, token, CSP, MEDIA/SHOTS/ICON/MODICON prefixes).
   - file_format: every path a service reads or writes under the data dir (instances, content.json, packs, presets,
     saved skins, backups, trash, world trash, audit log, health cache, mod snapshots, download state, window state).
   - external: every host in services/download_hosts.py and every endpoint called in services/*.py.
   - platform: tray_win, taskbar_win/linux/mac, window_ctl, cursor_pos, relaunch, osutil, longpath.
   - test: every tests/test_*.py with its test function names.
   - doc: every bullet under README "Features", plus CHANGELOG entries from the last 3 releases.
2. Golden recorder: a Python script that boots Api against fixtures (tests/*fx.py, fake servers) and records the
   JSON response of every api row for representative inputs (happy path + each validation error) into
   tests/golden_bridge/<method>.json. Where a method needs the network, use the existing fakes.
3. `cargo xtask ledger check`: fails on any `todo`, any `done` without `test`, any api row whose method is missing
   from the Rust handler registry (`vx-shell` exposes a `fn registered_methods() -> &[&str]`; stub it for now).
   `cargo xtask ledger report` prints counts per kind and per phase.
4. Phase assignment: each row gets `phase` (0-13) matching PLAN.md section 5.

Do not write product Rust code. Verify: the generated api count equals `grep -c "@bridge"` over vortexmc/api*.py, every
tests/ file appears once, every DEFAULTS key appears once. Report counts per kind and anything ambiguous.
```

## Phase 1: vx-core  (Opus)

```
Port vortexmc/core/* into crate `vx-core` (source of truth: the Python files and tests/test_paths_config.py,
test_secrets.py, test_hardening*.py, test_auth_redaction.py, test_events_tasks.py, test_longpath.py,
test_data_folder.py, test_trust_features.py).

Cover: errors.py (VortexError -> {code,message,details}, the `bridge` envelope as a proc-macro or wrapper that turns
any Err/panic into {ok:false,error:{code:"internal",...}} with redacted text), config.py + config_rules +
appearance_schema + config_migrate (schema-validate, keep known keys only, replace invalid with defaults and record
warnings, drop RETIRED keys, atomic write, recover from corrupt file; every migration step v1..current; byte-compatible
JSON), paths.py, datadir.py (per-OS location, VORTEXMC_HOME, --home, relocation), fsutil.py (atomic writes, replace_file),
longpath.py, security.py (redact_text, CSP, safe_relative, archive-entry safety, credential-name rules, URL allowlist
helpers), secrets.py, audit.py, events.py (EventBus), tasks.py (Task, cancel, progress), aioloop.py -> tokio runtime
handle, logging_setup, osutil, proc (child_env, spawn flags), imagecheck, nbt.py, textconfig.py, sourcetree.py,
sqlitefix, relaunch (only the data part; process restart is phase 2).

Contract tests: feed every config fixture the Python tests use (and 200 fuzzed inputs recorded from Python) through
both implementations and require identical sanitised output and identical warning lists. Redaction: port every
redaction test vector; add a property test that no token-shaped string survives redact_text.
Mark ledger rows config/*, file_format/*, parts of http (CSP) done. Document the crate API in crates/vx-core/README.md
so later Sonnet phases can use it without redesign (error type, Task API, event emission trait, Paths).
```

## Phase 2: Shell and bridge shim  (Opus)

```
Build crate `vx-shell` (binary `vortexmc`): the window, the localhost UI server, and the pywebview compatibility shim.
Sources: vortexmc/main.py, core/uiserver.py, services/{window_ctl,window_state,tray_win,taskbar*.py,cursor_pos,
relaunch,startup_log,onboarding(window parts)}, ui/js/api.js, ui/js/preboot.js, ui/js/splash/*, tests/test_shell*.py,
test_window_*.py, test_webview_smoke.py, test_system_browser.py, test_taskbar.py, test_open_folder.py.

Deliver:
1. ADR (docs/rust-rewrite/adr/0001-shell.md): confirm wry+tao+axum or pick Tauri 2, with reasons covering frameless
   mode + `.pywebview-drag-region`, tray, taskbar progress, window state restore, multi-monitor placement (`placement`),
   min size 900x600, WINDOW_BG first-paint colour per theme, WebKitGTK and WebView2 behaviour.
2. UI server on 127.0.0.1 with the same checks: Host header must be 127.0.0.1/localhost, per-run random token for
   /media/, /shots/, /icon, /modicon/, exact MIME map, keep-alive, CSP from core security, path-traversal safe static
   serving of vortexmc/ui (and ui/dist chunks), same cache headers.
3. Bridge shim: an init script that defines window.pywebview.api.<every ledger api method> as async functions posting
   {id, method, args} over IPC and resolving with the {ok,data} envelope, then fires `pywebviewready` only when all
   methods are attached. Methods are generated from the ledger/handler registry, so adding a handler adds the method.
   Backend->JS events through `window.__vx_emit(name, data)` with JSON-safe escaping and drop-on-closing like push_event.
   Handlers run on tokio, never blocking the UI thread; long handlers return and report via Task events as Python does.
4. boot_query (appearance in the URL for first paint), splash rules (not for Lite, reduced motion, user-off, CLI/deep
   links), CLI (--debug, --home, --no-splash, vortexmc:// link), single-instance behaviour as Python has it, window
   state save/restore, window_action/window_resize/quit_app, tray + close_to_tray + minimize_on_launch, taskbar
   progress (Windows, Linux, macOS stub), relaunch/restart_app, frame args for the drawn title bar.
5. A minimal `registered_methods()` plus a handler trait so Sonnet phases only add handlers.

Verify: `vortexmc --home /tmp/x` boots the unchanged UI on Linux, themed on first paint, `app_info` and `get_config`
round-trip through the shim, and test_ui_wiring-style checks (every api name the JS calls exists) pass.
```

## Phase 3: vx-net and downloads  (Opus)

```
Port networking and downloads into `vx-net`. Sources: services/{net,download_hosts,downloader,download_queue,
download_center,verify,apicache,prefetch,icon_cache,webapi}.py, api_feel.py (downloads, prefetch), tests/
test_downloader.py, test_download_queue.py, test_prefetch.py, test_icon_cache.py, test_background_cache.py, test_hardening.py.

Requirements: HTTPS-only; host allowlist identical to download_hosts.py (same patterns, redirect re-check,
`check_redirect_uri`); User-Agent built from release_info identity; hash verification (sha1/sha256/sha512 as used);
parallel downloads honouring `downloads.max_parallel`; resumable (Range, partial files, persisted queue that survives
restart, `downloads.resume` ask/auto/off); cancel/pause/resume; progress events with the same payloads; shared asset
and library cache; API response cache semantics (TTL, stale-while-error, key shape); proxy and timeout behaviour as
Python; taskbar progress hook; list_downloads/resume_downloads/pause_download/dismiss_downloads/prefetch/
cancel_prefetch handlers.
Test with the Python tests' fake server (tests/fakeserver.py) plus: kill the process mid-download and resume; truncated
and wrong-hash bodies rejected and removed; redirect to a non-allowlisted host rejected. Report throughput versus Python.
```

## Phase 4a: Accounts and auth  (Opus)

```
Port accounts. Sources: services/{accounts,account_sessions,sessions,sessions_offline,msa,mojang(auth parts),
ely_sessions,ely_skins,elyby,tokenvault,authlib_injector,offline_skin_server,skins,saved_skins,local_skins,
skin_catalog,home_media(skin parts)}.py, core/secrets.py, api_accounts.py, api_skins.py, api_home_media.py,
tests/test_accounts_instances.py, test_microsoft*.py, test_elyby*.py, test_offline_skin_server.py, test_skin_*.py,
test_local_skins.py, test_secrets.py, test_auth_redaction.py, fakemsa.py, fakeely.py.

Must keep: offline accounts with deterministic offline_uuid; Microsoft device/redirect flow including
check_redirect_uri, the owner-gate/flag state exactly as Python (see test_owner_gate.py, docs/STATE.md), Xbox/XSTS/
Minecraft token chain, refresh and expiry; Ely.by sign-in and skin source; multiple accounts, switcher, active account,
sign-out; tokens only in the OS keyring (same service/account names) with the encrypted-file fallback tokenvault.py
uses; authlib-injector for Ely.by launch; offline skin server (local textures, capes, variants classic/slim);
skin upload, variant, reset, cape set; skin catalog; saved skins; custom home skin PNG; get_cursor_support/position.
Test: against fakemsa/fakeely end to end; grep logs, audit log and diagnostics output for any token (must be none).
Read existing keyring entries written by the Python app. Report anything in the flow you could not reproduce.
```

## Phase 4b: Versions, Java, launch  (Opus)

```
Port the game launch path. Sources: services/{mojang,mojang_rules,game,launch,gameproc,java,java_detect,quickplay,
logparse,presence,discord_ipc,perf(launch parts)}.py, api_game.py (list_versions, launch_instance, stop_instance,
get_console, export_console, list_java, install_java, remove_java), tests/test_mojang.py, test_launch.py, test_java.py,
test_logparse.py, test_console_feed.py, test_discord.py, test_elyby_launch.py.

Requirements: version manifest and per-version JSON including legacy and modern argument formats and rule evaluation
(os, arch, features); libraries, natives extraction, assets index, logging config; classpath order; Java selection per
Minecraft version (required_java) with detection (java_detect) and managed downloads; JVM args merge (instance
jvm_args, memory_mb, width/height, presets, Ely.by authlib agent, offline skin server); quickplay (server/world);
process supervision with live console events (same event name and line shape), stop, crash exit detection, playtime/
sessions/longest_session stats written like Python; minimize_on_launch; Discord IPC rich presence (minimal/full).
Build a launch-command matrix test: for 12 fixtures (vanilla old/new, Fabric, Quilt, Forge, NeoForge, offline,
Microsoft, Ely.by, custom java, custom args, quickplay, Horizon-excluded), assert the Rust argv/env/cwd equals the
Python one byte for byte (export from Python with a tool under tools/). Never launch a real game in CI.
```

## Phase 5: Instances, loaders, worlds, media  (Sonnet, then Opus review)

```
Port these Python modules into crates `vx-game` (instances, loaders) and `vx-content` (worlds, media), following
crates/vx-core/README.md for errors, tasks, events and paths. Python is the spec; match behaviour and file output.

Scope and sources:
- instances.py, instance_icons.py, instance_import.py (create/read/update/delete, icon upload and generated glyphs,
  open folder), api_game.py (list_instances, get_instance, create_instance, update_instance, set_instance_icon,
  upload_instance_icon, instance_delete_info, delete_instance, open_instance_folder).
- loaders.py, loader_meta.py, loader_install.py, api_loaders.py (Fabric, Quilt, Forge, NeoForge; switchable versions;
  reinstall).
- backups.py, worlds.py, world_facts.py, world_copy.py, world_transfer.py, world_trash*.py, trash.py, removal.py,
  api_worlds.py, api_world_transfer.py, api_feel.py (trash and storage usage), storage_usage.py, core/nbt.py use.
- servers.py, server_ping.py, home_servers.py, api_media.py (servers, screenshots), screenshots.py, mod_icons.py,
  api_home.py (servers, notifications), notifications.py.
Tests to port: test_accounts_instances.py, test_loaders.py, test_instance_icons.py, test_worlds.py, test_world_trash.py,
test_world_transfer*.py, test_trash.py, test_removal.py, test_servers.py, test_notifications.py, test_storage_usage.py,
test_instances_browser.py (backend part), worldfx.py, worldmovefx.py.
Rules: undo toasts and trash instead of confirmation dialogs must behave identically (retention days/size from config);
world transfer plan/start/undo keep their stages and events; every handler listed above is registered under its exact
Python name. After each module: update ledger rows, port its tests, run cargo test -p <crate>.
Do not change vx-core. If you need something it lacks, stop and list it.
```

## Phase 6: Content and modpacks  (Sonnet; plan resolution Opus)

```
Split in two sessions.

6a (Opus): content_plan.py, modpack_resolve.py, content_apply.py, content_types.py, health dependency hooks. Design the
Rust resolver (required dependencies, version/loader/MC compatibility, source preference Modrinth vs CurseForge,
incompatible results hidden or marked, one-click install with dependencies, conflicts) and the apply/rollback transaction
(mod_snapshots.py, update-all rollback, switch version). Output a short design in docs/rust-rewrite/adr/0002-content.md
and the resolver crate API; port test_content_rules.py, test_content_install.py with contentfx.py.

6b (Sonnet): everything else, using the 6a API.
Sources: modrinth.py, curseforge.py, content.py, content_store.py, modmeta.py (Fabric, Quilt, Forge, NeoForge, legacy
mcmod.info, nested jars, size caps), mods.py, mod_updates.py, mod_checks.py, mod_icons.py, packs.py, pack_*.py,
pack_scan.py, pack_presets.py, pack_updates.py, pack_horizon.py, modpacks.py, modpack_*.py (mrpack, CurseForge zip,
export, update, state, files), provenance.py, api_content.py, api_mods.py, api_packs.py, api_modpacks.py.
Tests: test_content_*.py, test_mods.py, test_mod_icons.py, test_packs*.py, test_modpacks.py, test_prefetch.py (content),
packsfx.py. Keep: enable/disable by renaming x.jar <-> x.jar.disabled; content.json shape; shader pack presets and
engine offers/installs; resource-pack drag reorder (options.txt order); .mrpack and CurseForge zip export with
preview_modpack_export; CurseForge key from config/env; pack thumbnails.
Every handler registered under its exact name; update ledger rows as you go.
```

## Phase 7: Health, perf, repair, crash  (Sonnet, then Opus review)

```
Port the health system. Opus pre-work (10 minutes): read services/health.py and health_rules/base.py and write
crates/vx-health/CONTRACT.md fixing the Rule trait, Finding shape (level red/amber/blue, id, title, fix action,
ignorable) and caching (health_cache.py). Then Sonnet ports.

Sources: health.py, health_rules/* (conflicts, crashes, deps, duplicates, files, horizon, horizon_mods, java, jvmargs,
mcloader, mixed, ram, base), health_fixes.py, health_scan.py, health_ranges.py, health_cache.py, health_remote.py,
repair.py, crash.py, safe_mode.py, fast_mode.py, perf.py, risky_settings.py, diagnostics.py, config_backup.py,
verify.py, security_center.py, mod_checks.py, api_health.py, api_perf.py, api_security.py (all 15 methods).
Tests: test_health.py, test_repair_*.py, test_perf*.py, test_security*.py, test_hardening_runtime.py, healthfx.py,
tests/golden/*. Behaviours that must remain: pre-launch compatibility check with launch gating, one-click fixes,
ignore/unignore, per-instance health badge, crash analyzer naming the culprit mod, Safe mode launch, repair re-verify
and re-download, reinstall loader, reset/restore instance config, JVM presets, RAM recommendation, Fast mode catalog
+ install_fast_mods + create_fast_instance, security center (clear caches, clear stored tokens, audit log, redacted
diagnostics preview/save, verify instance files and report, instance zip import review).
Every health rule gets one ported fixture proving identical findings.
```

## Phase 8: Import  (Opus for gate and archives, Sonnet for formats)

```
Port import. Sources: importers.py, import_sources.py, import_launchers.py, import_formats.py, import_detect.py,
import_identify.py, import_tree.py, import_run.py, instance_import.py, api_import.py, api_security.py (pick_instance_zip,
review_instance_import, install_instance_import), tests/test_import*.py, test_importers*.py, test_imports.py,
importfx.py, prismfx.py, test_security.py (archive parts).

Opus part: the review screen contract (discard/install, nothing touches the instances dir before confirmation),
archive extraction safety (zip-slip, symlinks, absolute paths, size and ratio caps, device names on Windows), and a
hostile-archive corpus (extend tests with at least 25 malicious archives, all must be rejected with the Python error
codes). Sonnet part (after the gate lands): detection and conversion for official .minecraft, Prism, MultiMC and any
other launcher the Python code knows; copy vs link behaviours; mod/world/screenshot carry-over.
Handlers: list_import_sources, pick_import_folder, review_source_import, install_source_import, discard_source_import.
```

## Phase 9: Horizon  (Opus)

```
Port the whole Horizon integration (the largest high-risk area; it builds and runs untrusted code). Sources:
services/horizon*.py (horizon, _bundle, _browser, _buildcache, _buildenv, _build, _channels, _compat, _config, _history,
_mods, _native, _packs, _pipeline, _prepare, _profiles, _registry, _release, _server, _sets, _store, _toolchain,
_trust), pack_horizon.py, health_rules/horizon*.py, api_horizon.py (13), api_horizon_mods.py (25),
api_horizon_native.py (21), docs/HORIZON_NATIVE.md, tests/test_horizon*.py, test_packs_horizon.py,
test_world_transfer_horizon.py, nativefx*.py, fakehorizon.py, horizonmodsfx.py.

Preserve exactly: install/check-update/remove build, channels, convert_instance, prepare without the official launcher,
registry search/install, check/update/rollback mods, mod sets (save/remove/switch/undo), `.hpack` review/install/discard/
export, config read/write/undo, Safe mode, screenshots tab, Horizon server (setup/start/stop/logs/command), native mods
(add file/folder/dropped, toggle, remove, review, confirm, build, profiles, base status/move, logs, build cache,
toolchain, sandboxed build env, trust and consent: VortexMC asks before it builds anything), offline-only multiplayer
note, "Java mods do not run on Horizon" gating. Do not loosen trust or sandbox rules; if Rust offers a stronger isolation
option, add it behind the same UX. Port every test with fakehorizon; add tests that an unconfirmed build never runs.
```

## Phase 10: Home, onboarding, updater, appearance API  (Sonnet; updater Opus)

```
10a (Opus): updater. Sources: services/{updater,update_fetch,update_apply,update_manifest,minisign,ed25519,
release_notes}.py, packaging/make_update.py, release_info.py, tests/test_updater.py, test_release_notes*.py,
test_whatsnew_in_step.py. Ed25519 signature check over the manifest and payload hash, key pinned from release_info,
rollback-safe apply, `check_for_updates`, `install_update`, `get_release_notes`. Tampered/unsigned/downgrade feeds
must fail. Write the Rust make_update tool (keygen/sign) compatible with the existing key format.

10b (Sonnet): everything else.
Sources: services/{appearance,onboarding,notifications,home_media,home_servers,presence(config),data_folder,
app_services,window_ctl(api side),startup_log,cursor_pos,storage_usage}.py, api.py (run, app_info, get_config,
set_config, get_paths, open_folder, get_log_tail, list_tasks, start_demo_task, cancel_task, report_ui_error),
api_app.py (get_integrations, report_startup, window_action, window_resize, quit_app), api_appearance.py (export/import
theme and preset, set/clear background, set/clear look background, change, reset_appearance), api_home.py (onboarding,
data folder choose/reset/restart_app, notifications), api_feel.py (save_session), tests/test_appearance.py,
test_theme_system.py, test_design.py(backend), test_onboarding.py, test_data_folder.py, test_feel_api.py,
test_app_api.py, test_api.py, test_home_media.py, test_settings_rethink.py, golden/settings_controls.json,
golden/home_structure.json. Background image storage (16-hex file names, imagecheck), saved themes/presets (max 32),
per-instance and per-layout bindings, preset export/import and community URL validation, retired-key stripping.
```

## Phase 11: UI build pipeline and browser tests  (Sonnet)

```
The UI is unchanged; make it build and test against the Rust backend.
1. Port tools/build_ui.py (writes vortexmc/ui/dist chunks, hashes) to a Node script or `cargo xtask build-ui`.
   Output must load identically; compare the chunk manifest and run tests/test_ui_bundle.py-equivalent checks.
   Also port tools/{check_strings.mjs (keep), build_icons.py, ui_snapshot.py, ui_inventory.py} as needed.
2. Make the browser test suite backend-agnostic: tests/*_browser.py, test_a11y_browser.py, test_alive_browser.py,
   test_hero_browser.py, test_layout*.py, test_*layout*_pages.py, perf_budget.py, perf_hero.py, layoutfx.py. They must
   run against the Rust binary (launched with --home <tmp>) instead of the Python Api, and against ?mock=1 as before.
3. Add a test that fails if the JS calls an api name with no Rust handler (static scan of ui/js for
   window.pywebview.api / api.js `call(` names versus registered_methods()).
4. Run the five layouts (vortex, prismlayout, xmcllayout, critlayout, leatherlayout) x six themes smoke matrix and the
   tools/*layout_qa.py scripts. Fix backend gaps found, never UI code.
Report failing tests grouped by the phase that owns the missing handler.
```

## Phase 12: Packaging and CI  (Sonnet, then Opus review)

```
Replace PyInstaller packaging with Rust builds. Sources: packaging/{build.py,entry.py,VortexMC.spec,make_update.py,
release_notes.py,sync_whatsnew.py,README.md,linux/*,windows/vortexmc.iss}, .github/workflows/build.yml,
install.sh, requirements*.txt, THIRD_PARTY_LICENSES/*, tests/test_packaging.py.
Deliver: release profile (LTO, strip), UI assets embedded or shipped alongside, Windows installer via Inno Setup,
Linux AppImage + archive + .desktop file, the `rth_system_gtk` equivalent if still needed for WebKitGTK, WebView2
runtime check, icon and ico generation, `cargo-about` (or equivalent) replacing collect_licenses.py with the same
THIRD_PARTY_LICENSES layout, CI matrix (Linux, Windows) running fmt, clippy, tests, ledger check, build, and the signed
update manifest step exactly as documented (nothing signs or publishes by itself). Update packaging/README.md.
Never commit keys. Keep the version bump + CHANGELOG workflow intact.
```

## Phase 13: Parity audit and cutover  (Opus)

```
You are the final auditor. Assume previous phases made mistakes.
1. `cargo xtask ledger check` must pass; additionally sample 15% of `verified` rows per kind at random and re-verify
   by reading the Rust code and running the test; reopen any that fail.
2. Re-run the golden recorder against Python and Rust for every api method with fresh inputs; diff responses
   (types strict, key order ignored). Zero unexplained diffs.
3. Customizability sweep (docs/rust-rewrite/PLAN.md section 4): set every config key to a non-default value in Python,
   open the same data dir in Rust, confirm it is read, honoured, round-tripped and re-openable in Python. Do the same for
   saved themes/presets, bindings, backgrounds, custom skins, tab order/hidden, palette_recent, session, window, and all
   five layouts x six themes x nine fonts.
4. Upgrade/downgrade test from real Python-era data dirs (including one with Microsoft, offline and Ely.by accounts,
   Horizon instances, trash and world trash content, pending downloads, and an old config version).
5. Security review: run the hostile corpora, redaction vectors, allowlist and signature tests; review every `unsafe`,
   every process spawn and every file write outside the data dir.
6. Perf: tests/perf_budget.py, start-up time, idle RSS, large mod lists, 1000-instance fixture.
7. Produce docs/rust-rewrite/CUTOVER.md: results, N/A tests with reasons, known differences, rollback steps. Only after
   a human approves it, remove the Python tree in a separate commit.
```

---

## Review gate (any Sonnet phase, run on Opus)

```
Review the diff of phase <N> against the Python source and the ledger. Check, in order: (1) every ledger row for the
phase has code AND a test, (2) handler names and argument order equal Python's, (3) JSON output keys and types equal
the golden recordings, (4) security checks present (allowlist, hashes, path/archive safety, redaction), (5) on-disk
files readable by Python, (6) error codes and messages the UI shows are unchanged, (7) no UI file changed, (8) no
test silently dropped. List defects with file:line and fix the small ones. Output a pass/fail verdict per ledger row.
```
