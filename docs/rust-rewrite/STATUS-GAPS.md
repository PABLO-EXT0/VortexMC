# Rust rewrite: gap closing for phases 1 to 8

Branch `claude/rust-gaps-1-8`, on top of `claude/rust-phase-8-import-c0ebcf`. Nothing in `vortexmc/` (Python or UI) changed.
Python-side tooling only: `tools/rust_ledger/py_oracle.py` gained ops (`read_pack`, `textconfig`, `crash_parse`, `health_cache`,
`agent_arg`, `skin_server`, `check_zip`) and `record_golden.py` got option-check cases for the three `install_*` handlers.
Phase 9 was not started.

```
VX_REQUIRE_ORACLE=1 cargo test --workspace        # green
cargo clippy --workspace --all-targets -- -D warnings   # clean
cargo xtask ledger check --upto 8                 # still FAILED when this was written: 52 problems = 25 test rows, 3 other `todo` rows, 24 disputed platform rows (counted from the ledger in STATUS-GAPS2.md; the first draft said 29 and 27)
cargo xtask ledger report
```

## Decisions (made without asking, as instructed)

| Decision | Why |
|---|---|
| `Modpacks` and `PackFiles` live in `vx-content::modpack`; `vx-import::files` re-exports the same store | one archive-handle store for the instance zip and the modpacks, as in Python, without a crate cycle |
| `Modpacks` talks to Mojang and the loader lists through a small `GameMeta` trait; the sites through `Lookups` | tests inject stubs where Python's tests use `SimpleNamespace`; production uses `RealMeta` and `Sites` |
| options.txt bytes that are not UTF-8 are carried as U+10FF80..U+10FFFF and written back as the original bytes | Rust strings cannot hold Python's surrogate-escapes; round trip checked against Python (`vx-content/tests/packs.rs`) |
| Health cache is `<data>/health.db` with Python's four tables; keys for hashes (`path|size|mtime_ns`) and Java probes (`java|('path', size, ns)`) follow Python's repr | a Python-written cache opens in Rust and the reverse (`vx-health/tests/gaps.rs`). `CONTRACT.md` said `cache/health.sqlite`: that was wrong, fixed |
| `Launcher::launch_with(.., safe)` plus `SafeRun`, `ExitRecorder`, `look`, `skin_mod` hooks; vx-game stays free of vx-health/vx-content | the dependency direction of the crates |
| Windows tray / taskbar / macOS dock rows are `disputed`, not `done` and not moved | no Windows or macOS target is installed here (`cargo check --target x86_64-pc-windows-gnu` fails: no std). A row can only be `done` with a test that ran |
| `test_soft_model` and `test_settings_rethink` go to phase 11 (they were at 10) | both are UI tests (node, Playwright); nothing in phase 10's methods is involved |

## What was closed

### A. Phase 6 (vx-content)
- **Modpacks**: `.mrpack` and CurseForge read (`formats.rs`, checked against Python on 25 archives), resolve, review, install as a
  new instance, update/switch with one undoable change and rollback, export (`.mrpack`, CurseForge zip), all 10 bridge methods.
  Archive safety is the fixed `check_zip` (duplicates seen). Ported all 17 tests of `test_modpacks.py` plus a CurseForge export test.
- **Packs**: add/drop a pack file (`install.rs`), shader presets (`presets.rs`), pack updates, version switch, engine (Iris) install
  and lookup (`updates.rs`), renames follow updates and undo (`manager.rs`), 11 bridge methods. Ported `test_packs_shaders.py` (13/13)
  and the missing cases of `test_packs.py`.
- Modrinth-incompatible lookup (`health_remote.py`) is in `vx-health/src/remote.rs`; it feeds the `modrinth_incompatible` rule through the cache.
- Horizon pack code (`pack_horizon.py`, `.hshader`) stays for phase 9 and answers "not ported yet" on Horizon instances.

### B. Phase 7 (vx-health)
- `repair.rs` (local state, verify, read-only check, loader reinstall with `.bak`, config reset/restore), `verify.rs`,
  `crash.rs` (history + analyzer, compared with Python on 9 texts, fed to the `crashes` rule and the launcher's exit hook),
  `remote.rs`, `cache.rs`, `safe_mode.rs`, `fast_mode.rs`, `diagnostics.rs`, `security_center.rs`, `services.rs` (17 bridge methods).
- `files` rule now gets `repair.local_state`; the engine reports `last_crash`, announces repair suggestions and runs a background scan.
- Phase 8's "download the game after import" option is wired to `repair.verify_span` (`vx-import/src/bridge.rs`).
- Not run against a real Forge/NeoForge JDK step (see doubts). RAM advice was already there (`perf.rs`).

### C. Phase 4
- Offline skin server, authlib-injector, agent arguments in the launcher (`vx-game/src/launch/{skinserver,authlib,launcher}.rs`);
  launch matrix grew from 12 to **16 fixtures** (loader instances with agents and quick play), byte for byte against Python.
- Skin catalog (`skin_catalog.rs`), Ely.by skin copies and routing (`ely_skins.rs`), `set_offline_cape`.
- Discord IPC and presence (`vx-shell/src/{discord_ipc,presence}.rs`), minimal/full, against a fake socket; all 10 Python tests.
- Quick play: the resolver was already registered by `ContentServices`; the matrix now has singleplayer and multiplayer fixtures.
- Cursor position (`cursor_pos.rs`): Windows `GetCursorPos`, X11 via libX11 loaded at run time, unsupported on Wayland/macOS as in Python.
- `textconfig` and `sourcetree` were already ported (phases 6 and 8); their rows are done.
- Windows tray written (`tray_win.rs`, cfg(windows)); **not compiled** (see Still open).

### D. Fixes and missing tests
1. options.txt Latin-1 bytes: fixed and checked against Python (`changing_a_pack_list_keeps_latin1_bytes_exactly`).
2. Forge installer: `forge_installer_flow_failure_and_bad_checksum_with_a_fake_installer` (fake installer jar + fake `java` script; no JDK, no network).
3. Launch matrix: 16 fixtures, loaders included.
4. `install_source_import`, `install_instance_import`, `install_modpack`: option-check goldens recorded from Python; the shell's golden test now compares 338 cases.
5. `vx-core/tests/zip_contract.rs`: `check_zip` equals Python's on hand-built archives including three duplicate-entry vectors; the vx-import corpus already had them.

## E. Audit

1. **API count**: 258 `@bridge` methods; `grep -c @bridge vortexmc/api*.py` says 259 because `api_util.py`'s docstring mentions it.
   Introspecting `Api`: 258 public callables, all bridge-wrapped, none missing from the ledger, none in the ledger but not on `Api`, no method
   defined in two mixins, no `setattr`/`__getattr__` registration. No discrepancy. The shell's registered-method test keeps the Rust side equal.
2. **Moved rows** (51 `phase_locked` rows differ from the generator's first guess). Reviewed:

| Rows | From to | Verdict |
|---|---|---|
| trash methods, storage usage, icon, modicon, instance methods, quickPlay file, textconfig backups, import methods, sourcetree files, `downloads.sqlite`, `vortex.sqlite`, `osutil.*`, `paths`, `uiserver` | various | legitimate: the code lives in the phase it was moved to, all `done` with tests |
| `instance_import:*` (4 file formats) | 5 to 7 | legitimate move, now `done` through the phase 8 corpus |
| `verify:verify.json`, `authlib` URL, `offline_skin_server` files | 3/4a to 7/4b | legitimate, now `done` |
| `home_servers.json`, `test_appearance`, `get_storage_usage` | 4b/1/3 to 10 | legitimate (home and appearance APIs are phase 10) |
| `test_horizon_skins` | 4a to 9 | legitimate (Horizon) |
| `test_background_cache`, `test_ui_wiring` | 3 to 11, 11 to 2 | browser test stays 11; ui_wiring is earlier work, still `todo` |
| `test_prefetch` | 3 to 6 | legitimate (content targets) but still `todo` here |
| `test_hardening`, `_runtime`, `test_trust_features` | 1 to 7 | legitimate (security center) but still `todo` |
| `test_soft_model`, `test_settings_rethink` | 1 to **10** | **wrong, corrected to 11** (UI tests); not a gate trick but the phase was wrong |

No row looked moved only to pass a gate; two had the wrong phase and were corrected.
3. **`app_info.python`**: kept as Python's key shape; it holds `Rust <rustc version>`. The About page still labels the row "Python". Decision item
   for the user: change the UI label (a UI change, so it waits for phase 11), or keep a Python-looking value until cutover. Nothing changed.
4. **Keychain compatibility** has still only been checked against Python's code layout. Manual checklist for a real desktop (Linux Secret Service, then Windows Credential Manager):
   1. With the Python app, sign in with a Microsoft and an Ely.by account, close it.
   2. Start the Rust app on the same data folder: both accounts must show as signed in, no sign-in prompt, Home skin visible.
   3. Launch a game online with each account; check the server sees the right profile.
   4. Sign out in the Rust app, start the Python app: the account must ask to sign in again (the item was deleted, not left behind).
   5. Sign in with the Rust app, open it in the Python app: the account must work without a new sign-in.
   6. Check with `secret-tool search service vortexmc` (Linux) that there is one item per account and no duplicate with an extra `target` attribute that the Python app ignores.

## Rows moved in this change
- `test_soft_model`, `test_settings_rethink`: 10 to 11 (above). Platform rows `tray_win.*`, `taskbar_win.*`, `taskbar_mac.*` (24): `todo` to `disputed` (cannot be verified here). Nothing else changed phase.

## Tests ported or added
`modpacks.rs` (19), `packs_shaders.rs` (13), `packs.rs` (+5), `skin_override.rs` (3), `skin_catalog.rs` (7), `ely_skins.rs` (4), `skinserver.rs` (3),
`java.rs` (6), `discord.rs` (8), `cursor.rs` (2), `loaders.rs` (+1 Forge installer), `launch.rs` (+1 stop, matrix 16), `zip_contract.rs` (1),
`open_url.rs` (1), `vx-health/tests/{gaps,security,fast_mode}.rs` (8 + 4 + 3), golden test 227 to 338 cases.

## Still open (nothing hidden)
Ledger gate `--upto 8` failed with 52 problems when this was written: 25 test rows `todo`, 3 other `todo` rows (`api/open_microsoft_login`, `api/restart_app`, the Modrinth page endpoint) and 24 platform rows `disputed` (the earlier text said 27 test rows; the ledger is the authority). Round 2 is in STATUS-GAPS2.md.
- **Test rows, `todo`, phases 1 to 7** (25 by the ledger), each partly ported with the remaining cases named in its ledger notes: `test_accounts_instances`,
  `test_console_feed`, `test_data_folder`, `test_elyby`, `test_elyby_launch` (the real-JVM agent test and the GitHub jar download), `test_feel_api`,
  `test_hardening`, `test_hardening_runtime`, `test_health`, `test_launch`, `test_local_skins`, `test_microsoft`, `test_microsoft_flows`,
  `test_mojang`, `test_open_folder`, `test_owner_gate`, `test_perf` (Fast mode done; Perf refusals and `create_fast_instance` end to end not), `test_perf_feel`,
  `test_prefetch`, `test_repair_crash_security`, `test_security_center`, `test_shell`, `test_trust_features`,
  `test_ui_wiring`, `test_webview_smoke`. This is test-by-test porting of ~400 Python test functions that I did not finish. Owner: a follow-up of this branch
  (phases 1 to 7), except the parts that truly need phase 10 (bridge methods of home/onboarding/data folder) or 11 (JS, browser), which the notes say.
- **Windows and macOS code** (tray, taskbar progress, named-pipe Discord connection, `GetCursorPos`, `rundll32`): written, never compiled or run. Owner: phase 12 (CI with Windows and macOS runners); the `disputed` rows stop the gate until then.
- Real keychain interop (checklist above), a real JDK run of the Forge/NeoForge installer, a live Modrinth Fast mode catalog.
- Horizon pieces inside these modules (pack updates, `.hshader`, safe mode): phase 9.
- System dialogs (`pick_modpack_file`, `add_pack_file`, `save_diagnostics`' folder): slots on the services, filled by the window in phase 10.
- `WindowController` still gets a no-op "last played" and "play" in `App::build` (phase 2 stub; tray "Play" needs phase 10's home data).

## Parity doubts for review
1. `OfflineSkinServer` is byte-identical to Python's for the metadata and 204/404 answers; the profile body's base64 payload carries each server's own port, so it is compared decoded and with the port masked.
2. U+10FF80.. as an escape character: a real options.txt containing those private-use characters would be rewritten as bytes. Not expected in practice.
3. `SecurityCenter` opens the keychain only while Microsoft sign-in is on (Python's `sessions.vault` is `None` otherwise); an Ely.by-only setup with sign-in off therefore shows "no tokens" like Python does.
4. `system.txt` in the diagnostics names the Rust backend instead of Python (version line differs on purpose).
5. `Presence` waits on a condition variable with a timeout instead of `threading.Event.wait`; same schedule (3, 5, 10 s retries, 15 s check), tested through `step()`.
6. `read_pack` compared with Python on 25 archives; archives outside that set rely on the same code paths but are untested.
7. The Forge installer test uses a fake `java`; a real installer's output layout is only as faithful as the fake.
8. `health_remote` fills with 4 OS threads (Python 4 pool workers); ordering of lookups can differ, results do not.
9. `needs_x64` is tested only for its host-independent branches.
10. The earlier doubts of STATUS.md, STATUS-5-7.md and STATUS-8.md still stand, except STATUS-5-7 doubt 1 (options.txt bytes: fixed) and doubt 5 (Forge installer: fake-installer test now exists), and doubt 6 (health cache: now sqlite).
