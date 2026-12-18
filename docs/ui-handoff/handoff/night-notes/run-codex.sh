#!/bin/bash
# usage: run-codex.sh <name> <worktree> <brief>
S=/tmp/claude-1000/s/306288474776/scratchpad; R=/mnt/storage/VortexMC/GITCLONE/VortexMC
cat "$3" "$S/rules.md" | codex exec -m gpt-6-luna --sandbox workspace-write -c approval_policy="never" -c model_reasoning_effort="${EFFORT:-medium}" \
  -c sandbox_workspace_write.network_access=true --skip-git-repo-check \
  -C "$2" --add-dir "$R/.git" --add-dir /mnt/storage/VortexMC/VortexMC-UI-Final \
  -o "$S/$1.last.txt" - > "$S/$1.log" 2>&1
echo "exit $? for $1"
