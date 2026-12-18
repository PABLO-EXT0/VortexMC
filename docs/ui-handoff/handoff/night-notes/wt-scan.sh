#!/bin/bash
R=/mnt/storage/VortexMC/GITCLONE/VortexMC
S=/tmp/claude-1000/s/306288474776/scratchpad
OUT=$S/worktree-cleanup.md
KEEPRE='sakura|nice-joliot|happy-kilby|brave-chatelet|night-|handoff|agent-a101808651cd7f500'
HK=refs/heads/claude/happy-kilby-9b9cae
ROWS=$S/wt-rows.tsv; KEEP=$S/wt-keep.tsv; PRUN=$S/wt-prunable.tsv
: > "$ROWS"; : > "$KEEP"; : > "$PRUN"
git -C "$R" worktree list --porcelain > "$S/wt.txt"
path=""; head=""; branch="(detached)"; pr=0
flush(){
  [ -z "$path" ] && return
  [ "$path" = "$R" ] && return
  if echo "$path $branch" | grep -qE "$KEEPRE"; then
    t=0; [ -d "$path/target" ] && t=$(timeout 60 du -sk "$path/target" 2>/dev/null | cut -f1)
    printf '%s\t%s\t%s\n' "$branch" "$path" "${t:-0}" >> "$KEEP"; return
  fi
  if [ ! -d "$path" ] || [ $pr = 1 ]; then
    printf '%s\t%s\n' "$branch" "$path" >> "$PRUN"; return
  fi
  dirty=$(timeout 60 git -C "$path" status --porcelain 2>/dev/null | wc -l)
  h=N; git -C "$R" merge-base --is-ancestor "$head" "$HK" 2>/dev/null && h=Y
  m=N; git -C "$R" merge-base --is-ancestor "$head" main 2>/dev/null && m=Y
  sz=$(timeout 60 du -sk "$path" 2>/dev/null | cut -f1); [ -z "$sz" ] && sz=0
  safe=N; { [ "$dirty" -eq 0 ] && { [ $h = Y ] || [ $m = Y ]; }; } && safe=Y
  printf '%s\t%s\t%s\t%s\t%s\t%s\t%s\n' "$branch" "$path" "$head" "h=$h m=$m" "$dirty" "$sz" "$safe" >> "$ROWS"
}
while IFS= read -r line || [ -n "$line" ]; do
  case "$line" in
    worktree\ *) flush; path=${line#worktree }; head=""; branch="(detached)"; pr=0;;
    HEAD\ *) head=${line#HEAD };;
    branch\ *) branch=${line#branch refs/heads/};;
    prunable*) pr=1;;
  esac
done < "$S/wt.txt"
flush
{
echo "# Worktree cleanup scan"
echo
echo "Primary checkout excluded. Containment: h = ancestor of claude/happy-kilby-9b9cae, m = ancestor of main."
echo
echo "## Removable candidates (non-KEEP)"
echo
echo "| Branch | Path | HEAD | Contained | Uncommitted | Size | Safe |"
echo "|---|---|---|---|---|---|---|"
while IFS=$'\t' read -r b p hd c d s sf; do
  echo "| $b | $p | ${hd:0:9} | $c | $d | $(numfmt --to=iec --suffix=B $((s*1024))) | $sf |"
done < "$ROWS"
echo
echo "## Prunable (missing directories)"
echo
if [ -s "$PRUN" ]; then echo "| Branch | Path |"; echo "|---|---|"; while IFS=$'\t' read -r b p; do echo "| $b | $p |"; done < "$PRUN"; else echo "None."; fi
echo
echo "## KEEP worktrees: target/ sizes"
echo
echo "| Branch | Path | target/ |"
echo "|---|---|---|"
while IFS=$'\t' read -r b p t; do echo "| $b | $p | $(numfmt --to=iec --suffix=B $((t*1024))) |"; done < "$KEEP"
echo
echo "## Safe to remove"
echo
awk -F'\t' '$7=="Y"{n++; tot+=$6} END{printf "Count: %d\nSpace: %s\n", n+0, (tot+0)}' "$ROWS" | sed "s/Space: \([0-9]*\)$/Space: \1 KB/"
echo
awk -F'\t' '$7=="Y"{print "- " $1 " (" $2 ")"}' "$ROWS"
echo
echo "Uncommitted count: $(awk -F'\t' '$5>0' "$ROWS" | wc -l)"
echo "Prunable count: $(wc -l < "$PRUN")"
} > "$OUT"
echo "done $OUT"
