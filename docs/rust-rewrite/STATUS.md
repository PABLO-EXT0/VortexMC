# Rust rewrite: status after phases 0 to 4b

Branch `claude/rust-rewrite-plan-680de2`, one commit per phase. Nothing in `vortexmc/` (Python or UI) was changed.

## How to check it

```
cargo test                                  # 162 tests; needs python3 for the oracle/fake-server tests
VX_REQUIRE_ORACLE=1 cargo test              # CI mode: a missing Python is a failure, not a skip
cargo clippy --all-targets -- -D warnings
cargo xtask ledger report                   # counts per kind and per phase
cargo xtask ledger check --upto 4b          # the gate for the phases done so far (fails: see "Open rows")
cargo run -p vx-shell -- --home /tmp/vx     # the window, serving the unchanged UI
```

## How parity is checked

Most tests do not restate Python's behaviour by hand; they ask Python itself.

- `tools/rust_ledger/py_oracle.py`: Rust tests send the same input to the real Python functions and require identical
  output (config sanitise/merge on 600 fuzzed inputs, every migration step, byte-identical `config.json`/`.bak`,
  `json.dumps`, path/host/name checks, redaction, `boot_query`, window placement, bridge argument-count errors, the
  token vault's keychain layout both ways, offline UUIDs, library resolution, `build_command`, shlex, log parsing).
- `tools/rust_ledger/fakeserver_ctl.py` and `fake_ctl.py`: the Rust download, Microsoft and Ely.by tests run against
  `tests/fakeserver.py`, `tests/fakemsa.py` and `tests/fakeely.py` themselves.
- `tests/golden_bridge/*.json`: 227 methods' responses recorded from the Python `Api` (validation cases for every
  required argument, curated happy paths). The ported handlers are checked against them.

## Per phase

| Phase | Result |
|---|---|
| 0 Ledger | `docs/rust-rewrite/ledger/*.json` generated from the Python tree (258 api, 13 events, 174 config keys, 140 routes, 183 file formats, 75 external, 66 platform, 140 test files, 53 doc bullets). `cargo xtask ledger check/report/mark`. Re-running the generator keeps progress and marks vanished rows `disputed`. |
| 1 vx-core | Errors + envelope, Python-exact JSON writer, config schema/rules/appearance/migrations, paths + data-folder pointer, atomic fs, security (archives, paths, hosts, JVM risks, redaction, CSP), secrets, audit log, event bus, tasks, logging, process tree, osutil, NBT, image headers. README documents the API for later phases. |
| 2 vx-shell | tao + wry window (ADR 0001), axum UI server with Python's checks and headers, pywebview shim generated from the ledger (Python defaults and TypeError texts), window state/controller, taskbar (gdbus on Linux), CLI, dev-only HTTP bridge (`VORTEXMC_DEV_HTTP_BRIDGE=1`) for browser tests. |
| 3 vx-net | Trusted hosts, HTTP helpers, resumable parallel downloader, sqlite download queue, download center, API cache, WebApi (ETag), icon cache, prefetch. Real SIGKILL-mid-download-then-resume test. Throughput on the same fake server: Python 171 MiB/s, Rust 571 MiB/s. |
| 4a accounts | accounts.json, token vault on the OS keychain with Python's item layout, Microsoft device flow end to end, refresh rotation, expiry, owner gate, Ely.by (2FA, renew), Microsoft and local skins, saved skins. No token on disk or in logs (asserted). |
| 4b launch | Rules, manifest/version JSON, libraries, assets, natives, Java detect/install, command line, game process. The launch matrix (12 fixtures) gives argv byte-identical to Python. A vanilla instance launches end to end. |

## Open rows and why (all recorded in the ledger notes)

- **The full UI does not boot on Rust yet.** Start-up also calls `get_onboarding`, `report_startup` and Home methods
  (phase 10). `app_info`, `get_config`, `list_tasks` and `list_accounts` already answer through the shim.
- Windows-only pieces are written but unbuilt here: the tray (Python's is Windows-only, so Linux behaviour matches),
  the taskbar progress via tao. Nothing was compiled for Windows or macOS.
- Not ported yet: `core/textconfig.py` (phase 6 uses it), `core/sourcetree.py` (phase 8), skin catalog, Ely.by skin
  copies, offline skin server, authlib-injector, Discord presence, cursor-position readers (always "unsupported").
- Launch covers vanilla Java instances only: loader instances need phase 5's metadata merge, Horizon phase 9, the
  health gate and safe mode phase 7, quick-play resolution phase 5.
- Several Python test files are ported in part; their rows stay `todo` with what is missing in `notes`.

## Parity doubts for review

1. `app_info.python` now holds `Rust <rustc version>`; the About page still labels the row "Python" (a UI change).
2. Keychain interop with entries written by Python's `keyring` is designed for (same service/account names, same
   item layout, verified against Python's TokenVault code) but **not tested against a real Secret Service or
   Credential Manager**: the `keyring` crate adds a `target` attribute on Linux when writing; reading Python-written
   items should match on service + username. Check on a real desktop before cutover.
3. OS error texts imitate Python's `[Errno N] text: 'path'` but may differ in rare cases.
4. Python floats the downloader's ETA/speed with `str.format`; Rust formatting can differ by one in the last digit.
5. The ledger's phase guess for a few rows was corrected and locked (`phase_locked`); see the diff of the ledger.
