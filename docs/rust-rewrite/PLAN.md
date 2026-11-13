# VortexMC Rust rewrite: plan

Status: proposal. Prompts to run each phase are in [PROMPTS.md](PROMPTS.md).

## 1. What is being rewritten

Today VortexMC is two things glued by a bridge:

| Part | Size | Notes |
|---|---|---|
| Python backend | ~160 service modules (~24k lines), 27 core modules (~3k), 25 `api_*.py` bridge classes (~330 methods) | pywebview, httpx, keyring, cryptography |
| Web UI | ~330 hand-written JS/CSS files, 5 layouts, 6 themes, a built `ui/dist/chunks` bundle | Talks to the backend only through `window.pywebview.api.<method>()` (returns `{ok,data}` / `{ok:false,error}`) and `window.__vx_emit(name, data)` events |
| Tests | ~150 test files, golden JSON, fake MSA/Ely.by/Horizon/server fixtures | The oracle for parity |

## 2. Core decision: rewrite the backend, keep the UI byte-for-byte

"No feature loss and no customizability left out" is the hard requirement. The UI holds almost all of the customizability (layouts, themes, presets, hero skin, motion, sounds, command palette, tab order) and it is already finished and tested. Rewriting it adds risk and no benefit.

So:

1. **The Rust app serves the existing `vortexmc/ui` tree unchanged** and injects a small shim that provides `window.pywebview.api.*` and fires `pywebviewready`. Every backend method keeps its exact name, argument order and `{ok,data}`/`{ok:false,error:{code,message,details}}` envelope. `window.__vx_emit` events keep their names and payloads.
2. **On-disk formats stay identical** (config.json, instance folders, `content.json`, trash, backups, keyring entry names, audit log, caches). An existing user upgrades in place, and can still downgrade, until cutover is declared.
3. **Parity is machine-checked, not remembered.** Phase 0 generates a *Feature Ledger* from the Python code. CI fails if the Rust build misses any ledger row.

If a later phase wants to change UI behaviour, that is a separate change after cutover.

### Proposed stack (Opus may revise in the Phase 2 ADR)

- Cargo workspace, edition 2021+, `tokio`, `reqwest` (rustls), `serde`/`serde_json`, `thiserror`, `tracing`.
- Shell: `wry` + `tao` (closest to pywebview: frameless window, drag region, `evaluate_script` for events), `tray-icon`, `axum` for the token-guarded localhost UI server (keeps the CSP, host check, `/media`, `/shots`, `/icon`, `/modicon` routes).
- Crypto and archives: `sha1`/`sha2`, `ed25519-dalek` (updater), `zip`, `tar`, `flate2`, `keyring`.
- Crates: `vx-core`, `vx-net`, `vx-game`, `vx-content`, `vx-health`, `vx-horizon`, `vx-import`, `vx-shell` (bin), `vx-ledger` (parity tooling).
- JS asset build (`tools/build_ui.py` -> `ui/dist`) moves to a Node script or a Rust `xtask`; output must be identical in behaviour.

## 3. Feature Ledger (what "nothing lost" means)

Phase 0 produces `docs/rust-rewrite/ledger/*.json`, one row per item, each with `id`, `source` (file:line), `kind`, `status` (`todo|done|verified`), `rust_path`, `test`. Kinds:

| Kind | Seed from | Known contents (non-exhaustive, the generator is authoritative) |
|---|---|---|
| `api` | every `@bridge` method in `vortexmc/api*.py` | accounts (14), appearance (11), app (8), content (11), feel (12), game (19), health (13), home (17), home_media (6), horizon (13), horizon_mods (25), horizon_native (21), import (6), loaders (4), media (16), modpacks (14), mods (9), packs (22), perf (6), core api (13), security (15), skins (7), worlds (11), world_transfer (10) |
| `event` | every `push_event` / `__vx_emit` name | task progress, downloads, console, notifications, update, etc. |
| `config` | `core/config.py` `DEFAULTS` + `SCHEMA`, `appearance_schema.py`, `config_rules.py` | see section 4 |
| `route` | `ui/js/routes.js`, `pages/*` | every page and tab |
| `http` | `core/uiserver.py` | `/media/`, `/shots/`, `/icon`, `/modicon/`, static, CSP, host and token checks |
| `file-format` | services that read or write disk | instances, content.json, packs, presets, saved skins, backups, trash, world trash, audit log, health cache, snapshots |
| `external` | `net.py`, `download_hosts.py` | Mojang, Modrinth, CurseForge, Microsoft, Ely.by, Horizon, Discord IPC, loader meta, update feed |
| `platform` | `tray_win`, `taskbar_*`, `window_ctl`, `cursor_pos`, `relaunch`, `osutil` | Windows and Linux (macOS best effort) |
| `layout` / `theme` / `font` | `layouts/registry.js`, `css/themes`, `FONTS` | vortex, prismlayout, xmcllayout, critlayout, leatherlayout; 6 themes; 9 fonts |
| `test` | `tests/*.py` | each Python test is ported to Rust or to a backend-agnostic harness, or explicitly marked N/A with a reason |
| `doc` | README feature list, docs/*, CHANGELOG | each bullet maps to ledger rows |

Gate: `cargo xtask ledger check` fails on any `todo`, any `done` without a test, or any Python API method with no Rust handler of the same name.

## 4. Customizability that must survive (checklist the ledger enforces)

- `ui.*`: theme (dark, light, amoled, glass-dark, glass-light, high-contrast), accent, custom `colors` tokens (bg, surface, surface-2, surface-hover, border, text, text-dim, text-3, danger, success, warning), nav (sidebar/top), `tabs_order`, `tabs_hidden` (settings is locked), density, radius 0-24, font (onest, system, atkinson, native, humanist, geometric, rounded, serif, mono), `bg_image` (stored 16-hex file), `bg_blur`, `bg_dim`, `glass_intensity`, `reduced_transparency`, `reduced_motion`, `follow_system_motion`, language, splash, lite, hero, `hero_skin`, sound and `sound_volume`, `pointer_effects`, layout (5), `nav_compact`, `title_bar` (frameless), `palette_recent`, `instances_view`, `instances_sort`.
- Appearance schema: tint_hue, tint_strength, warmth, surface_style, glass_blur/opacity/sat, border_strength, shadow_strength, ui_scale, tint_auto, skin_source (account/custom/flat), skin_file, skin_variant, cape_file, flat_file; saved themes and presets (max 32 each), per-instance and per-layout bindings (max 256), theme and preset export/import, community URL validation, retired-key dropping and `config_migrate` (v1..v7+).
- `launcher.*`: minimize_on_launch, check_updates, tray, close_to_tray, discord_rpc, discord_detail, start_on, prefetch. `downloads.*`: max_parallel 1-32, resume ask/auto/off. `trash.*` and `world_trash.*` retention. `session` restore. `window` geometry. `onboarding` steps (welcome, look, folder, profile, import, instance, done).
- Per instance: name, icon (upload or generated), memory_mb, width/height, java_path, jvm_args, loader and loader_version, playtime and sessions stats, per-instance look, JVM presets, fast mode, quickplay, safe mode, ignored health findings.
- Data folder relocation (`choose_data_folder`, `reset_data_folder`, restart), `--home`, `--debug`, `--no-splash`, `vortexmc://` link arg.
- Env and files: `.env`, `config.local.json`, `VORTEX_DISCORD_CLIENT_ID`, `microsoft_client_id`, `curseforge_api_key`, `VORTEXMC_HOME`.

## 5. Phases

Model key: **O** = Opus (design, security, concurrency, tricky parity), **S** = Sonnet (mechanical, spec-driven porting and tests). Every Sonnet phase ends with an Opus review gate (`R`) that is small and listed in the table.

| # | Phase | Model | Depends on | Exit gate |
|---|---|---|---|---|
| 0 | Ledger and parity harness | O | none | Ledger JSON complete, `xtask ledger` runs, golden recordings of bridge responses captured from Python |
| 1 | Workspace, `vx-core` (errors, envelope, config, paths, fs, security, audit, tasks, events, logging) | O | 0 | Config round-trips every Python fixture byte-equivalent; redaction and path/archive safety tests ported |
| 2 | Shell: window, UI server, JS shim, tray, taskbar, window state, relaunch, CLI | O | 1 | Existing UI boots on Rust with `?mock`-free bridge, first paint themed, splash and title bar work |
| 3 | `vx-net` and downloads (allowlist, hashing, resumable parallel downloader, queue, center, cache, prefetch) | O | 1 | Downloader, queue, apicache tests ported; kill-and-resume works |
| 4a | Accounts and auth: offline, Microsoft, Ely.by, token vault, keyring, session refresh, skins/capes, offline skin server, authlib-injector | O | 1, 3 | Against `fakemsa`/`fakeely`; tokens never in logs |
| 4b | Versions, Java, launch, game process, console, playtime, Discord presence | O | 3, 4a | Launch command line equals Python's for a fixture matrix |
| 5 | Instances, loaders (Fabric, Quilt, Forge, NeoForge), icons, backups, worlds, world transfer, trash, world trash, servers, ping, screenshots, NBT | S (+R) | 1, 3, 4b | Format fixtures equal; undo and trash behave identically |
| 6 | Content: Modrinth and CurseForge, content plan, apply, mods, mod metadata from jars, mod icons, updates and rollback, packs and shaders, presets, modpacks (mrpack, CurseForge zip), export | S (+R); plan and dependency resolution O | 3, 5 | Content tests ported; install, update, rollback, export round-trip |
| 7 | Health, perf, repair, crash analyzer, safe mode, fast mode, JVM presets, RAM advice, verify, diagnostics, config backup | S (+R); rule engine contract O | 5, 6 | Every health rule has a ported fixture; findings equal Python's |
| 8 | Import: launcher detection, `.minecraft`, Prism, MultiMC, instance zip, review screen | O for review-gate and archive safety; S for formats | 5, 6 | Hostile-archive corpus rejected |
| 9 | Horizon: status, install, channels, registry, mods, sets, packs, `.hpack`, native mods (build, trust, toolchain, buildenv, profiles, bundle), server, config, convert | O | 3, 5, 7 | Native build trust gate and consent flow identical; `fakehorizon` suite green |
| 10 | Home, onboarding, notifications, release notes, updater (Ed25519, minisign), home media, skins catalog, hero data, storage usage, appearance and presets API | S (+R); updater signature path O | 1, 3 | Updater rejects unsigned and tampered feeds; presets export/import round-trip |
| 11 | UI build pipeline and browser test suite on the Rust backend | S | 2 | All `*_browser.py` style tests pass (Playwright or the existing harness) driving the Rust app; bundle identical in behaviour |
| 12 | Packaging, CI, installers (Inno Setup, AppImage, `.desktop`), signing hooks, THIRD_PARTY_LICENSES | S (+R) | 2 | Artifacts build on Windows and Linux; `packaging/` docs updated |
| 13 | Parity audit, upgrade path, cutover | O | all | Ledger 100% `verified`; in-place upgrade and downgrade test from a real Python data dir; perf budget met |

Phases 3, 4a, 5 can overlap after 1; 6-10 can overlap after 5. Never run two writers on the same crate.

## 6. Why Opus here and Sonnet there

- **Opus**: anything where a subtle error loses data, leaks a token, runs untrusted code, or silently changes behaviour: auth and token storage, downloader concurrency and resume, launch argument assembly, archive and path safety, updater signatures, Horizon native builds, import review gate, the shell/JS shim, and the final parity audit.
- **Sonnet**: porting a service whose Python source and tests are the spec: file-format services, content provider clients, health rules, API handlers, packaging scripts. Each Sonnet prompt names the source files, the tests to port and the exact output to match, so the model needs no design freedom.

## 7. Risks and how the plan handles them

| Risk | Handling |
|---|---|
| Quiet feature loss | Ledger gate (section 3) plus test-port rule: no Python test is dropped without an `N/A` reason reviewed in Phase 13 |
| Behaviour drift in JSON shapes | Golden bridge recordings from Python (Phase 0); Rust handlers diff against them, key order ignored, types strict |
| Data-dir incompatibility | Formats frozen; Phase 13 runs upgrade and downgrade on real copies |
| Webview differences (WebKitGTK, WebView2) | `wry` uses the same engines pywebview does |
| Rust Horizon native builds execute untrusted code | Phase 9 keeps consent, trust, sandbox env and build cache rules 1:1 |
| Keyring entries lost | Same service and account names; Phase 4a reads existing entries |
| Scope creep | Nothing new ships before cutover; ideas go to `docs/rust-rewrite/AFTER.md` |

## 8. Definition of done (cutover)

1. Ledger: zero `todo`, every `done` row `verified` by a passing test or recorded manual check.
2. All ported tests green on Linux and Windows CI.
3. A real Python-era data dir opens in Rust with no migration prompts and every instance launches.
4. UI diff: `git diff main -- vortexmc/ui` is empty except the build pipeline files agreed in Phase 11.
5. Startup and idle-memory budgets (`tests/perf_budget.py`) met or beaten.
6. Python tree removed in a separate final commit.
