#!/bin/bash
# usage: sweep.sh <layout> <WxH> <theme> <pages,comma>  -> out/<layout>-<size>-<theme>/<NN>-<page>.png : grim of the REAL window on the real display
L=$1; S=$2; T=$3; TOUR=$4; MS=${MS:-4000}
R=/mnt/storage/VortexMC/GITCLONE/VortexMC/.claude/worktrees/native-sweep
OUT=/tmp/claude-1000/ns/out/$L-$S-$T; rm -rf $OUT; mkdir -p $OUT
W=${S%x*}; H=${S#*x}
CL='^(vortexmc|VortexMC|.*ortex.*)$'
export UISHOT_DISPLAY=wayland-1 UISHOT_THEME=$T UISHOT_MS=$MS
[ "$L" != vortex ] && export UISHOT_LOOK=1
cd $R
FULL="home,$TOUR"
target/fastrel/xtask uishot "$FULL" --layout $L --size $S --native-only > $OUT/xtask.log 2>&1 &
XP=$!
IFS=, read -ra PG <<< "$FULL"
( for i in $(seq 1 100); do
    a=$(hyprctl clients -j | python3 -c "
import json,sys
c=[w for w in json.load(sys.stdin) if w['class']=='vortexmc']
print(c[0]['address'] if c else '')")
    if [ -n "$a" ]; then hyprctl dispatch "hl.dsp.window.float({action='enable', window='address:$a'})" >/dev/null; hyprctl dispatch "hl.dsp.window.resize({x=$W,y=$H,exact=true,window='address:$a'})" >/dev/null; hyprctl dispatch "hl.dsp.window.center({window='address:$a'})" >/dev/null; break; fi; sleep 0.1; done ) &
seen=0
while kill -0 $XP 2>/dev/null; do
  f=$(ls /tmp/vx-uishot-*/raw/ 2>/dev/null | sort | sed -n "$((seen+1))p")
  [ $((seen+1)) -ge ${#PG[@]} ] && break
  if [ -n "$f" ]; then
    sleep $(python3 -c "print(max(0.5,$MS/1000-1.2))")
    g=$(hyprctl clients -j | python3 -c "
import json,sys
c=[w for w in json.load(sys.stdin) if 'ortex' in (w['class']+w['title'])]
print('%d,%d %dx%d'%(c[0]['at'][0],c[0]['at'][1],c[0]['size'][0],c[0]['size'][1]) if c else '')")
    k=$((seen+1)); n=$(printf %02d $k)
    if [ -n "$g" ]; then grim -g "$g" "$OUT/$n-${PG[$k]//[^a-zA-Z0-9-]/_}.png"; else echo "no window" >> $OUT/list.txt; fi
    echo "$n ${PG[$k]} $g" >> $OUT/list.txt
    seen=$((seen+1))
  else sleep 0.2; fi
done
wait $XP; echo done >> $OUT/list.txt
