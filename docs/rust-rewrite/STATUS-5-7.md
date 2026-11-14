# Rust rewrite: status after phases 5, 6 and 7

Branch `claude/rust-rewrite-phases-5-7-59b74c`, on top of `claude/rust-rewrite-plan-680de2` (phases 0 to 4b). Nothing in
`vortexmc/` (Python or UI) changed; `tools/rust_ledger/py_oracle.py` gained two ops (`health`, `ranges`).

```
cargo test                    # all green; the Python-backed tests need python3 (VX_REQUIRE_ORACLE=1 makes a missing one fail)
cargo clippy --all-targets -- -D warnings
cargo xtask ledger report
```

## What is done

| Phase | Crate / module | Ported | Parity check |
|---|---|---|---|
| 5 | `vx-game::instances` | instances CRUD, icons, risky-settings confirm, channel settling | `tests/instances.rs` |
| 5 | `vx-game::loaders` | Fabric/Quilt/Forge/NeoForge lists, profiles, installer run, merge, switch, config backup; launcher uses them | `tests/loaders.rs` (fake server) |
| 5 | `vx-content` worlds, world copy/trash/transfer, backups, trash, removal, storage usage | all of it, with undo toasts and retention from config | `tests/worlds.rs`, `tests/trash.rs` |
| 5 | servers, ping, home servers, screenshots, notifications, quick play | all of it | `tests/media.rs` |
| 5 | bridge | 50 handlers under their Python names | golden validation test (below) |
| 6a | `vx-content::content` | resolver (`plan`), apply/rollback (`apply`, `snapshots`), store, Modrinth + CurseForge clients, `Content` facade | `tests/content.rs` against `tests/fakeserver.py`; ADR `adr/0002-content.md` |
| 6b | `vx-content::mods` | jar metadata (4 loaders, nested jars, caps), manager (rename `.jar`/`.jar.disabled`, delete/undo), updates, duplicate check, provenance, mod icons | `tests/mods.rs` |
| 6b | `vx-content::packs`, `textconfig` | options.txt edits, pack formats and `pack.mcmeta`, listing, **resource-pack order (options.txt)**, remove/undo, shader engine detection and active shader | `tests/packs.rs` |
| 6b | bridge | content, mods and pack handlers (22 + 15) | golden validation test |
| 7 | `vx-health` | `CONTRACT.md`, version ranges, **11 rules** (files, mcloader, sides, deps, duplicates, conflicts, mixed, java, ram, jvmargs, crashes), engine (check, ignore/unignore, summaries, `health` event, **launch gate** wired into the launcher), one-click fixes, perf presets and recommendation | `tests/rules_oracle.rs` (19 fixtures compared with Python), `tests/engine.rs`, `tests/perf_fixes.rs` |

Every ported handler is registered under its exact Python name; `golden_validation_cases_match_for_phase5_and_6_methods`
replays the validation answers Python recorded (`tests/golden_bridge`) for all of them (210 cases, byte for byte).

## What is not done (ledger rows stay `todo`, with notes)

Phase 6: modpacks (`modpack_*.py`, `modpacks.py`, `api_modpacks.py`: .mrpack and CurseForge zip import, export with
`preview_modpack_export`, update, state), `pack_install.py` (drop/add pack file), `pack_presets.py` (shader presets),
`pack_updates.py` (update/switch packs, install Iris), `pack_horizon.py`, `api_packs.py`'s remaining 14 methods.

Phase 7: `repair.py` (verify/re-download, reinstall loader, reset/restore config; the `files` rule has no input until it
exists), `crash.py` (crash analyzer: the `crashes` rule has no input), `health_remote.py` (Modrinth incompatibilities),
`health_cache.py` (the sqlite cache; an in-memory one stands in), `safe_mode.py`, `fast_mode.py` (+ `install_fast_mods`,
`create_fast_instance`), `diagnostics.py`, `verify.py`, `security_center.py` (all 15 `api_security` methods), instance zip
import review (`instance_import.py`, needs phase 8's `import_formats`), `health_rules/horizon*.py` (phase 9).

Phase 5 deferrals: Horizon-only parts (`horizon_subtitle`, `horizon_build` check) wait for phase 9; the two screenshot
save dialogs need the window (`ContentServices.save_dialog`, phase 10); `test_feel_api.py` is not ported.

## Parity doubts for review

1. `textconfig` reads options.txt lossily when a byte is not UTF-8; Python keeps such bytes with `surrogateescape`. An
   unchanged file is never rewritten, but changing a pack list in a file with Latin-1 bytes would replace those bytes.
2. `Trash.put` takes a canonical path; Python uses `Path.resolve()`. They agree except for exotic mounts.
3. Search runs one OS thread per source (Python: thread pool of that size). Result order is the same.
4. `world_trash.retention` honours `VORTEX_WORLD_TRASH_SECONDS` only in debug builds (Python: only when not frozen).
5. A Forge/NeoForge installer run (real JDK + fake installer jar) has no Rust test yet; only the Fabric/Quilt profile
   path and the list/merge logic are tested.
6. The health engine keeps the per-jar cache in memory (Python: `cache/health.sqlite`), so a first check after a restart
   re-reads every jar once.
