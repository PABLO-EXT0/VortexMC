#!/bin/bash
# Interactive driver for the VortexMC release build under Xvfb, against a seeded dummy data home.
# usage:
#   vx.sh wait                 block until the review build exists (/home/user/review-bin/vortexmc)
#   vx.sh start N              Xvfb display :N (2560x1440), fresh fixture home /tmp/vxh-N, launch app (log /tmp/vx-N.log)
#   vx.sh shot N out.png       screenshot of the whole screen (the app window sits at top-left)
#   vx.sh win N                print window geometry
#   vx.sh click N X Y          left click at screen coords (also: rclick, dclick)
#   vx.sh move N X Y           hover
#   vx.sh scroll N X Y up|down [count]
#   vx.sh type N "text"        type text;   vx.sh key N Return|Escape|Tab|ctrl+a ...
#   vx.sh frames N prefix count gap_ms   burst of screenshots (for animations), prefix-00.png ...
#   vx.sh stop N               kill app + Xvfb for N
# Use your own N (given in your task) so reviewers don't collide.
BIN=/home/user/review-bin/vortexmc
REPO=/home/user/VortexMC
cmd=$1; shift
case "$cmd" in
  wait) until [ -x "$BIN" ]; do sleep 30; done; echo ready ;;
  start)
    N=$1; H=/tmp/vxh-$N
    "$0" stop "$N" >/dev/null 2>&1
    "$REPO/scripts/seed-fixture-home.sh" "$H" >/dev/null
    Xvfb ":$N" -screen 0 2560x1440x24 -nolisten tcp >/tmp/xvfb-$N.log 2>&1 &
    echo $! > /tmp/xvfb-$N.pid; sleep 1.5
    (cd "$(dirname "$BIN")" && DISPLAY=":$N" VORTEXMC_HOME="$H" RUST_LOG=info nohup "$BIN" >/tmp/vx-$N.log 2>&1 & echo $! > /tmp/vx-$N.pid)
    sleep 6; DISPLAY=":$N" xdotool search --name . getwindowgeometry 2>/dev/null | head -6; echo "home=$H log=/tmp/vx-$N.log" ;;
  shot) DISPLAY=":$1" import -window root "$2" ;;
  win) DISPLAY=":$1" xdotool search --onlyvisible --name . getwindowname %@ getwindowgeometry %@ ;;
  click) DISPLAY=":$1" xdotool mousemove "$2" "$3" sleep 0.1 click 1 ;;
  rclick) DISPLAY=":$1" xdotool mousemove "$2" "$3" sleep 0.1 click 3 ;;
  dclick) DISPLAY=":$1" xdotool mousemove "$2" "$3" sleep 0.1 click --repeat 2 1 ;;
  move) DISPLAY=":$1" xdotool mousemove "$2" "$3" ;;
  scroll) b=5; [ "$4" = up ] && b=4; DISPLAY=":$1" xdotool mousemove "$2" "$3" click --repeat "${5:-3}" "$b" ;;
  type) DISPLAY=":$1" xdotool type --delay 30 "$2" ;;
  key) DISPLAY=":$1" xdotool key "$2" ;;
  frames) N=$1; p=$2; c=$3; g=$4; for i in $(seq -w 0 $((c-1))); do DISPLAY=":$N" import -window root "$p-$i.png" & sleep "$(echo "$g/1000" | bc -l)"; done; wait ;;
  stop) N=$1; [ -f /tmp/vx-$N.pid ] && kill "$(cat /tmp/vx-$N.pid)" 2>/dev/null; [ -f /tmp/xvfb-$N.pid ] && kill "$(cat /tmp/xvfb-$N.pid)" 2>/dev/null; sleep 1; echo stopped ;;
  *) sed -n 2,16p "$0" ;;
esac
