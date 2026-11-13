# vx-core

The Rust port of `vortexmc/core/*`. Later phases build on this API without redesigning it.

## Errors and the bridge envelope

```rust
use vx_core::{VxError, VxResult, envelope};
fn handler(args: &[Value]) -> VxResult<Value> { Err(VxError::validation("name must be a non-empty string")) }
envelope(handler(&args)) // {"ok":false,"error":{"code":"validation","message":"…","details":{}}}
```

Constructors match the Python classes: `error`, `validation`, `not_found`, `network`, `rate_limited`, `fs`,
`not_configured`, `cancelled`, `confirm_required`, `internal`. `.with_details(json!({...}))` sets `details`.
`error::internal_envelope(method, what)` is the redacted "Unexpected error in {method}: …" for a panic.
`VxError::is_network()` is Python's `isinstance(e, NetworkError)` (true for `rate_limited` too).

## JSON on disk

`pyjson::dumps(&value, Style::Indent(2))` writes exactly what Python's `json.dumps` writes (ASCII escapes, float
`repr`, separators). `fsutil::write_json(path, &v, backup)` is the atomic writer every on-disk JSON file uses;
`read_json` / `read_json_backup` read them. `serde_json` is built with `preserve_order`, so maps keep insertion order
like Python dicts. Never write a Python-owned file with `serde_json::to_string*`.

## Config

`config::ConfigStore::new(path)`, `.load()`, `.get()` (with `version`), `.section("downloads")`, `.update(&patch)`,
`.warnings()`. `config::DEFAULTS`, `config::SCHEMA`, `config::sanitize`, `config::merge`, `config::migrate::migrate`.
Flags: `config::microsoft_login_enabled()`, `config::owner_gate_enabled()` (after `set_flag_dirs`).
`config::rules::{check_values, clean_name, THEME_RULES, PRESET_EXTRA, PRESET_RULES, RETIRED, ...}` serve the
appearance API (phase 10).

## Context, paths, secrets

`context::AppContext::create(Some(home))` builds paths (and creates them), logging, flags, config, secrets, the event
bus and the task manager, like Python's `AppContext.create`. `paths::Paths` has every folder as a method
(`instances_dir()`, `staging_dir()`, …), `folder(key)` for the UI allowlist and `as_dict()` for `get_paths`.
`paths::{default_data_dir, os_default_dir, read_pointer, write_pointer, clear_pointer, choose_target, carry_config}`
are the data-folder pieces. `secrets::Secrets` resolves env → `.env` → `config.local.json` → build values;
`microsoft()` gives a checked `MsApp`.

## Events and tasks

```rust
ctx.bus.emit("downloads", json!({...}));                       // EventBus::subscribe(handler, Some(name))
let task = ctx.tasks.start("Install Fabric", true, move |t| {  // runs on its own thread
    t.update(Some(0.5), Some("Half way"), Some("files"));     // throttled "task" events, Python payload
    t.check_cancelled()?;                                       // Err(cancelled) ends it as "cancelled"
    Ok(json!({"done": true}))                                   // result; t.set_public(v) for what the UI reads
});
```

`tasks::SubTask { task, lo, hi }` maps a stage's 0..1 into part of the bar. `TaskManager::shutdown` pauses
cancellable tasks (cancel mode `"pause"`, downloads stay resumable).

## Safety

`security::{safe_relative, safe_join, host_in, external_host, check_zip, read_member, extract_member, safe_extract,
open_jar, clean_file_name, hash_file, risky_jvm_args, redact_text, register_secret, CSP}` and `fsutil::inside`.
Archive helpers take a `security::Zip` from `open_zip` / `open_jar`. Every message is Python's word for word.

## Other modules

`audit::AuditLog` (audit.log lines), `logging::setup_logging` (ring buffer for `get_log_tail`, launcher.log),
`proc::{child_env, spawn_flags, stop_tree, start_new_copy}`, `osutil::{open_path, open_url, total_memory_mb}`,
`nbt::{loads, dumps}`, `imagecheck::{image_facts, strip_metadata}`, `longpath::long_path`, `release_info`.

## Parity tests

`tests/oracle_contract.rs` runs each input through Python (`tools/rust_ledger/py_oracle.py`) and Rust and requires
identical output: 300 fuzzed config files, 300 fuzzed patches, every migration step, byte-identical config files,
json.dumps, path/host/name checks and redaction. `VX_REQUIRE_ORACLE=1` makes a missing Python a failure (CI).
`tests/ported_core.rs` ports the Python tests listed in the ledger.

Not yet ported: `core/textconfig.py` (needed by phase 6 packs) and `core/sourcetree.py` (phase 8 import). Their
ledger rows stay `todo`. `core/sqlitefix.py` moves with the sqlite users (phase 3 queue, api cache).
