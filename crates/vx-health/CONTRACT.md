# vx-health contract (phase 7)

Fixed before porting, from `services/health.py`, `health_rules/base.py` and `health_cache.py`. Python is the spec; every
rule's findings are compared with Python's on fixtures (`tests/rules_oracle.rs`, through `tools/rust_ledger/py_oracle.py`).

## Finding

A finding is a JSON object with these keys, in this order (the UI and the golden files depend on it):

```
{ id, severity, rule_id, title, detail, mods_involved: [{path, title}] (max 12), evidence, fixes: [fix] }
```

* `severity`: `red` (will not launch) | `amber` (likely problem) | `blue` (tip). Sort rank red < amber < blue.
* `evidence`: `declared` (a mod's metadata, Mojang's version JSON or a documented rule says so) | `heuristic`.
* `id` is `sha1("{rule_id}|{key}|{sorted mod paths joined by ','}")[:12]`, so an ignore survives a re-check.
* `fix`: `{type, label, ...}`; types: `disable`, `enable` (paths), `find` (query), `update` (path), `update_loader`
  (loader), `switch_loader` (loader), `set_java` (major), `clear_java`, `set_memory` (mb), `remove_jvm_args`
  (tokens), `repair`, `reinstall_loader`.
* Per-jar rules (`mcloader`, `sides`) emit raw findings `{rule_id, severity, title, detail, fix, evidence}` from
  `check_mod`; the engine caches those by `"{sha1}|{mc}|{loader}|{loader_version}|{RULES_VERSION}"` and the rule's `run`
  turns them into findings. `RULES_VERSION` is `"1"`; bump it when a per-jar rule changes.

## Rule

```rust
pub trait Rule: Send + Sync {
    fn id(&self) -> &'static str;                      // the module name in Python: "files", "mcloader", ...
    fn run(&self, ctx: &Ctx) -> Vec<Value>;            // findings
    fn check_mod(&self, _m: &Mod, _mc: &str, _loader: &str, _lv: &str, _accepted: &[&str]) -> Vec<Value> { vec![] }
}
```

`RULES` = files, mcloader, sides, deps, duplicates, conflicts, mixed, java, ram, jvmargs, crashes.
`PER_MOD` = mcloader, sides. `HORIZON_RULES` = horizon, horizon_mods, crashes (phase 9).
`run_all(ctx)`: every rule in order; a rule that panics is logged and skipped (one bad rule never hides the others);
findings are de-duplicated by `id`, then sorted by `(rank(severity), rule_id, title)`.

## Ctx

`Ctx { instance, mc, loader, loader_version, mods: Vec<Mod>, version_meta, java_required, java_info, java_failed,
system_mb, crashes, remote (version id -> incompatible project ids), files (repair.local_state), per_mod, horizon }`.
`Mod { path ("mods/x.jar", always the turned-on name), file, enabled, size, mtime, sha1, variants (loader -> modmeta),
error, entry (content.json entry) }`; `title` = first variant's name, else entry title, else the file stem.

## Cache (`health_cache.py`)

Sqlite file `health.db` in the data folder (the file Python writes: `ctx.paths.root / "health.db"`): `get_many(namespace, keys)` / `put_many(namespace, {key:
value})`, namespaces `mods` (parsed jar metadata by sha1) and `mod_checks` (per-jar raw findings, Java probes).
Ported in vx-health/src/cache.rs; the engine uses it for file hashes, per-jar findings, Java probes and the Modrinth lookups.

## Ignore / unignore

`health.json` next to the instance: `{version: 1, ignored: {finding id: {reason, title, rule_id, at}}, summary}`; at most
200 ignored. Ignored findings are listed apart and never count towards the badge or the launch gate.

## Launch gate

`check(instance)` runs before every launch; any non-ignored `red` finding raises `launch_blocked` (details: the
findings) unless the caller passes `confirmed`. Safe mode launches skip the mod rules.
