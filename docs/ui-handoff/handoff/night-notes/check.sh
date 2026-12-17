#!/bin/bash
# usage: check.sh  -- post-merge checks on the worktree
cd /mnt/storage/VortexMC/GITCLONE/VortexMC/.claude/worktrees/brave-chatelet-eec0fe || exit 1
rc=0
if grep -rn '^<<<<<<<\|^=======$\|^>>>>>>>' crates docs tests Cargo.toml 2>/dev/null | grep -v '^Binary'; then echo "CONFLICT MARKERS FOUND"; rc=1; fi
cargo metadata --format-version 1 --no-deps >/dev/null 2>&1 || { echo "cargo metadata FAILED"; rc=1; }
FILES=$(git diff HEAD --name-only --diff-filter=ACMR -- '*.rs' ; git diff --name-only --diff-filter=U -- '*.rs')
FILES=$(echo "$FILES" | sort -u | grep . )
for f in $FILES; do [ -f "$f" ] && { rustfmt --edition 2021 --check "$f" >/dev/null 2>&1 || { echo "rustfmt FAIL: $f"; rc=1; }; }; done
for f in $FILES; do [ -f "$f" ] && [ "$(wc -l < "$f")" -gt 800 ] && [ "$(git show HEAD:"$f" 2>/dev/null | wc -l)" -le 800 ] && { echo "OVER 800 lines (new): $f"; rc=1; }; done
echo "check rc=$rc"
exit $rc
