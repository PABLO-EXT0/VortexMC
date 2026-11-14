# ADR 0002: content resolver and apply/rollback (phase 6a)

Status: accepted. Python is still the spec (`content_plan.py`, `content_apply.py`, `mod_snapshots.py`,
`content_types.py`, `content_store.py`); the Rust port lives in `crates/vx-content/src/content/`.

## Shape

```
UI id ─▶ Content::plan ─▶ Planner ─▶ Source (Modrinth | CurseForge) ─▶ plan (pure data)
                                                      │
UI "install" ─▶ Content::install ─▶ re-plan ─▶ Applier ─▶ staging ─▶ verify ─▶ move ─▶ ContentStore
                                                      └─▶ Change (history/<id>) for undo
```

* `types` – kinds, loader preference (Quilt accepts Fabric), `pick_best`, `safe_filename`, trusted download hosts.
* `source::Source` – the only thing the resolver knows about a site: `search`, `versions`, `version`, `titles`,
  `categories`, all answering in the normalized hit/version JSON. `Modrinth` and `CurseForge` implement it;
  tests implement it with a fake. A new site is one more implementation.
* `plan::Planner::plan(PlanRequest)` – breadth-first over required dependencies (max depth 8, max 40 items).
* `apply::Applier::apply(instance, plans, task, history, change, span)` – the transaction.
* `snapshots::{Snapshots, Change}` – per-instance undo (`history/`, newest 10 kept).
* `store::ContentStore` – `content.json`, keyed by path inside `minecraft/`.

## Resolver rules (identical to Python, covered by `tests/content.rs`)

1. **Version choice.** An explicit version id wins; otherwise `pick_best`: downloadable first, then release over
   beta over alpha, then preferred loader (Quilt before Fabric), then newest. A version outside the instance's
   (Minecraft, loader) is a *warning* (`incompatible_version`) for the main project; for a pinned dependency it falls
   back to the best fitting build.
2. **Required dependencies** are followed; `optional` and `embedded` are ignored; cycles are cut by a seen set.
   A required dependency with no fitting build is a *warning* (`no_version`), the main project's is *blocking*.
3. **Conflicts.** An `incompatible` dependency that is already installed from the same source is a *warning*
   (`conflict`).
4. **Source preference.** The caller names the source; search merges both (Modrinth first, results interleaved) and
   a slug present in both is one card with `also: [other source]`. Incompatible results are hidden (strict) or marked
   `compatible: false` when `show_incompatible`.
5. **Hostile input.** File names go through `safe_filename`, URLs through the host allow-list; both are *blocking*
   for the main project and *warnings* for dependencies. `force` never overrides a blocking problem.
6. **Re-plan on the backend.** Install takes ids, never URLs. A plan with warnings needs `force`.

## Transaction

1. Download every non-skipped item into `tmp/content-<id>/` with size and hash checks (`thorough`).
2. Only after all arrived: save the old files and their `content.json` entries into the `Change`, move the new files
   in, drop replaced files, keep a turned-off mod turned off, write `content.json`.
3. Failure anywhere before step 2 leaves the instance untouched; the staging folder is always removed.
4. `Change::commit` writes `manifest.json` only when something was replaced or a history name was given; otherwise the
   change is discarded. Undo checks every restore target first so it never half-happens.

Callers that also change other files (modpack update, update-all, switch version) pass their own `Change` and commit
or discard it themselves.

## Differences from Python

* `Source` returns `VxResult<Value>`; hit/version shapes are `serde_json::Value`, as in Python dicts, so the UI sees
  byte-identical JSON.
* The search thread pool is `std::thread::scope` (one thread per source).
* CurseForge's missing-key error is raised before any request goes out (Python raised it from the headers callback).
