# Worktree cleanup scout: digest (INCOMPLETE)

## Status
Blocked. The scout toolset has Read, Write, Grep and Glob only. No shell, so `git worktree list`, `git status`, `git merge-base --is-ancestor` and `du -sh` could not run. No cleanup table was produced and nothing was deleted.

## What was observed (read-only)
- Worktree admin metadata: `/mnt/storage/VortexMC/GITCLONE/VortexMC/.git/worktrees/` has many entries, including `agent-*`, `sakura-*`, `motion-stage5`, `nice-joliot-90e44d`, `sakura-review`, `sakura-ci`.
- Grep for `agent-` in `gitdir` files matched at least 20 `agent-*` admin entries. The first 20 were e.g. `agent-a101808651cd7f500` (KEEP), `agent-af271315153bffcf4`, `agent-a14f05d281078d58d`, `agent-a11a5000b640e2ce9`, `agent-a57f6797081b71f6f`.
- `/mnt/storage/VortexMC/GITCLONE/VortexMC/.claude/worktrees/` contains NO `agent-*` directories (Glob returned none). So those admin entries are likely stale or point elsewhere. Not verified: each `gitdir` file would need to be read to confirm the target path.
- The `.claude/worktrees/` tree is large (74k+ files in the listing), so `du` on it is needed.

## Needed to finish (run in a shell)
1. `git -C /mnt/storage/VortexMC/GITCLONE/VortexMC worktree list --porcelain`
2. For each non-KEEP `agent-*` worktree: `git -C <wt> status --porcelain | wc -l`, `git -C <wt> rev-parse HEAD`, `git merge-base --is-ancestor <sha> claude/happy-kilby-9b9cae` and `... main`, `du -sh <wt> <wt>/target`.
3. Confirm the `gitdir` paths for the `agent-*` admin entries before deciding which worktree directories exist.

## Gotchas
- The brief's write path (`/tmp/claude-1000/s/306288474776/scratchpad/worktree-cleanup.md`) was not used. This scout may write only inside `.agent-notes/`.
- Nothing was removed or changed.
