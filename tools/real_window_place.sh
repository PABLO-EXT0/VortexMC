#!/bin/bash
# usage: tools/real_window_place.sh <pid> <W> <H>: float, size and move the window to (60,60)
a=$(hyprctl clients -j | python3 -c "import json,sys;print([w['address'] for w in json.load(sys.stdin) if w['pid']==$1][0])")
hyprctl dispatch "hl.dsp.window.float({action='enable', window='address:$a'})" >/dev/null
hyprctl dispatch "hl.dsp.window.resize({x=$2,y=$3,exact=true,window='address:$a'})" >/dev/null
hyprctl dispatch "hl.dsp.window.move({x=60,y=60,exact=true,window='address:$a'})" >/dev/null
sleep 1; hyprctl clients -j | python3 -c "import json,sys;[print(w['at'],w['size']) for w in json.load(sys.stdin) if w['pid']==$1]"
