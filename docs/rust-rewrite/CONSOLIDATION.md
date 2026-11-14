# Rust rewrite: branch and worktree consolidation

Nothing was pushed; the local branches were the only copy, so every step below was checked before anything was deleted.
`vortexmc/` is untouched (`git diff main -- vortexmc/` is empty). Phase 9 was not started.

## Inventory (before)

| worktree | branch | HEAD | state |
|---|---|---|---|
| `rust-gaps2` (target) | `claude/rust-gaps-9-prep` | 7bc81e8 | clean |
| `rust-phases-1-8-deferred-68d16f` | `claude/rust-gaps-1-8` | 114b77c | clean |
| `rust-phase-8-import-c0ebcf` | `claude/rust-phase-8-import-c0ebcf` | c441d3e | clean |
| `rust-rewrite-phases-5-7-59b74c` | `claude/rust-rewrite-phases-5-7-59b74c` | 3ea14e7 | clean |
| `rust-rewrite-plan-680de2` | `claude/rust-rewrite-plan-680de2` | cddf184 | clean |
| `rust-rewrite-plan-prompts-e3f62f` | `claude/rust-rewrite-plan-prompts-e3f62f` | 7eb5b3b | clean |
| (no worktree) | `claude/rust-phases-1-8-deferred-68d16f` | 854633e (= `main`) | n/a |
| `changelog-github-sync-488fd9` | `claude/changelog-github-sync-488fd9` | 61606b4 | clean, out of scope, left alone |

No worktree had uncommitted changes, so no "wip" commit was needed.

## Backups
* Tags `backup/<branch>` on the tip of all 7 in-scope branches (kept; never deleted by this task).
* Bundle `/mnt/storage/VortexMC/GITCLONE/vortexmc-rust-backup.bundle` (`git bundle create --all`, 39.7 MB), `git bundle verify` passed.

## Merge
`git log claude/rust-gaps-9-prep..<branch>` was empty for all six other branches: the target was built on top of them, so they were already contained. No merge commit and no conflict, hence nothing to resolve. `git merge-base --is-ancestor <branch> claude/rust-gaps-9-prep` succeeded for all six. `docs/rust-rewrite/PLAN.md` and `PROMPTS.md` are on the target.

## Verification of the consolidated tree (nothing changed in code, results equal the last run)
| | before | after |
|---|---|---|
| `VX_REQUIRE_ORACLE=1 cargo test --workspace` | 520 passed, 0 failed | 520 passed, 0 failed |
| `cargo fmt --check`, `clippy -D warnings` | clean | clean |
| `ledger check --upto 8` | 20 problems | 20 problems |
| `check_cases.py` | 6 maps ok | 6 maps ok |

## Cleanup
* Worktrees removed (plain `git worktree remove`, then `prune`): the five in-scope ones other than the target.
* Branches deleted with `git branch -d` (none refused): `claude/rust-gaps-1-8`, `claude/rust-phase-8-import-c0ebcf`, `claude/rust-rewrite-phases-5-7-59b74c`, `claude/rust-rewrite-plan-680de2`, `claude/rust-phases-1-8-deferred-68d16f`, `claude/rust-rewrite-plan-prompts-e3f62f`.
* Target renamed `claude/rust-gaps-9-prep` to **`rust-rewrite`** (still in worktree `.claude/worktrees/rust-gaps2`; the directory name was not changed). The tag `backup/claude/rust-gaps-9-prep` keeps the old name.
* `.claude/worktrees/` was already in `.gitignore`.

## Final state
Worktrees: main checkout (`main`), `changelog-github-sync-488fd9` (untouched), `rust-gaps2` (`rust-rewrite`, 7bc81e8 plus this file).
Branches: `main`, `claude/changelog-github-sync-488fd9`, `rust-rewrite`. Seven `backup/*` tags remain.
`git worktree prune` also dropped a stale entry (a deleted scratch directory under /tmp from another session).
