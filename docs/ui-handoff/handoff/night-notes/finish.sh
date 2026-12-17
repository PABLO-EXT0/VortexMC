#!/bin/bash
# usage: finish.sh <run> <worktree-suffix> "<commit msg>"  -> commits, shows summary
S=/tmp/claude-1000/s/306288474776/scratchpad; W=/mnt/storage/VortexMC/GITCLONE/VortexMC/.claude/worktrees/night-$2
head -c 1200 $S/$1.last.txt; echo; echo "--- usage-limit hits: $(grep -ci 'usage limit\|exceeded your' $S/$1.log)"
cd $W; git status --short | head -30
git add -A -- . ':!NIGHT-REPORT*.md'; git diff --cached --quiet && { echo "nothing to commit"; exit 0; }
C=$(cat $S/owner-count); if [ "$C" -ge 5 ]; then A=(--author="Claude <noreply@anthropic.com>"); echo 0 > $S/owner-count; else A=(); echo $((C+1)) > $S/owner-count; fi
git commit -q "${A[@]}" -m "$3" && git log --format='%h %an %s' -1
git show --stat HEAD | grep -E '\.(slint|rs)' | awk '{print $1, $3}' | sort -k2 -n -r | head -25
