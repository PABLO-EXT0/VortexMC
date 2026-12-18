#!/bin/bash
# usage: pass2.sh <run> <worktree-suffix> <page> <spec> "<mockup list>"
S=/tmp/claude-1000/s/306288474776/scratchpad; W=/mnt/storage/VortexMC/GITCLONE/VortexMC/.claude/worktrees/night-$2
mv $W/NIGHT-REPORT.md $W/NIGHT-REPORT-1.md 2>/dev/null
{ echo "TASK $1 part 2: the first pass of this page is committed (see NIGHT-REPORT-1.md and git log). It is far too thin for the detail in the mockups. This pass must make it COMPLETE and pixel-faithful. Mockups: $5."
  echo "Method: open each mockup PNG (Windows and Linux) and write, in NIGHT-REPORT.md, an inventory of every visible element (every control, label, icon, chip, row, column, menu option, divider, empty space) with approximate x, y, w, h and font size. Then implement every item in split page-local components (each .slint ≤500 lines; many files are fine). Add hover, pressed, focus, disabled, loading, empty and error states. Wire every control to a real callback and view-model field. Finally mark each inventory item done, or say why not."
  echo "Also read /tmp/claude-1000/s/306288474776/scratchpad/mockup-audit.md if it exists: use its canonical values where a mockup disagrees with the others."
  echo; sed "s/<PAGE>/$3/g; s#<SPEC>#$4#g" $S/page-common.md; } > $S/$1-2.md
EFFORT=high nohup $S/run-codex.sh $1-2 $W $S/$1-2.md > $S/$1-2.runner 2>&1 &
echo "started $1-2"
