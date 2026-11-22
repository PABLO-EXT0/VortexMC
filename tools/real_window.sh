#!/bin/bash
# Real-window run against a temp COPY of the owner data (config, accounts, instance.json only; never the real dir).
# usage: tools/real_window.sh <layout> <WxH> [binary]   prints the pid; then float it with tools/real_window_place.sh <pid> <W> <H>
# Do NOT wrap the launch in flock (the app inherits the lock); flock only the mouse.py / grim calls.
L=$1; S=$2; B=${3:-/mnt/storage/VortexMC/GITCLONE/VortexMC/.claude/worktrees/vortexmc-native-ui-port-840932/target/fastrel/vortexmc}
SRC=$HOME/.local/share/vortexmc; D=/tmp/claude-1000/mt/own-$L; rm -rf $D; mkdir -p $D/instances
cp $SRC/config.json $SRC/accounts.json $D/ 2>/dev/null; cp -r $SRC/backgrounds $D/ 2>/dev/null
for i in $SRC/instances/*; do n=$(basename $i); mkdir -p $D/instances/$n; cp $i/instance.json $D/instances/$n/ 2>/dev/null; done
python3 - <<PY
import json
c=json.load(open('$D/config.json')); c['ui']['layout']='$L'; c['ui']['splash']=False
c['window']={'width':${S%x*},'height':${S#*x}}
c.setdefault('onboarding',{}).update({'state':'done','skipped':True})
c['launcher']['start_on']='home'; c.pop('session',None)
json.dump(c,open('$D/config.json','w'))
PY
WAYLAND_DISPLAY=wayland-1 env -u DISPLAY $B --native --no-splash --home $D > /tmp/claude-1000/mt/own-$L.log 2>&1 &
echo $!
