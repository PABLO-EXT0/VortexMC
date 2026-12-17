#!/bin/bash
# usage: vcommit.sh "<message>" [paths...]  Commits in the brave-chatelet worktree with the authorship rotation.
# With paths, commits only those paths (for parallel agents). Concludes an in-progress merge when no paths are given.
S=/tmp/claude-1000/s/306288474776/scratchpad; cd /mnt/storage/VortexMC/GITCLONE/VortexMC/.claude/worktrees/brave-chatelet-eec0fe || exit 1
exec 9>$S/vcommit.lock; flock 9
msg=$1; shift
if [ $# -gt 0 ]; then git add -A -- "$@"; else git add -A -- . ':!NIGHT-REPORT*.md'; fi
if git diff --cached --quiet && [ ! -f "$(git rev-parse --git-dir)/MERGE_HEAD" ]; then echo "nothing to commit"; exit 0; fi
C=$(cat $S/owner-count); if [ "$C" -ge 5 ]; then A=(--author="Claude <noreply@anthropic.com>"); N=0; else A=(); N=$((C+1)); fi
if [ $# -gt 0 ]; then git commit -q "${A[@]}" -m "$msg" -- "$@"; else git commit -q "${A[@]}" -m "$msg"; fi && echo $N > $S/owner-count && git log --format='%h %an %s' -1
