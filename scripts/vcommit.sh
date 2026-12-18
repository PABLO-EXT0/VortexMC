#!/bin/bash
# usage: scripts/vcommit.sh "<message>" [paths...]
# Commits in this worktree with the authorship rotation: 5 commits as the owner
# identity, then 1 as Claude. The counter lives in the git dir (untracked).
# With paths, commits only those paths (for parallel agents). Concludes an in-progress merge when no paths are given.
# Initial counter value comes from VCOMMIT_COUNT (default 0) the first time the script runs.
set -u
cd "$(git rev-parse --show-toplevel)" || exit 1
G=$(git rev-parse --git-dir)
COUNTER=$G/vcommit-owner-count
if [ ! -f "$COUNTER" ]; then echo "${VCOMMIT_COUNT:-0}" > "$COUNTER"; fi
if command -v flock >/dev/null 2>&1; then
  exec 9>"$G/vcommit.lock"; flock 9
fi
msg=$1; shift
if [ $# -gt 0 ]; then git add -A -- "$@"; else git add -A -- . ':!NIGHT-REPORT*.md'; fi
if git diff --cached --quiet && [ ! -f "$G/MERGE_HEAD" ]; then echo "nothing to commit"; exit 0; fi
C=$(cat "$COUNTER"); if [ "$C" -ge 5 ]; then A=(--author="Claude <noreply@anthropic.com>"); N=0; else A=(); N=$((C+1)); fi
if [ $# -gt 0 ]; then git commit -q "${A[@]}" -m "$msg" -- "$@"; else git commit -q "${A[@]}" -m "$msg"; fi && echo $N > "$COUNTER" && git log --format='%h %an %s' -1
