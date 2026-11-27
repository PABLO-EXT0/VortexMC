#!/bin/bash
# Live preview of the native UI in slint-viewer (no cargo). See docs/native-ui/LIVE_PREVIEW.md.
#   tools/preview.sh --list
#   tools/preview.sh --mock <a|b|c> <home|instances|icon> [out.png] [light]   redesign direction mockups
#   tools/preview.sh <layout> <page> [WxH] [theme]        live window on the Hyprland display, reloads when a .slint changes
#   tools/preview.sh --watch <layout> <page> [WxH] [theme] [out.png]  offscreen PNG redrawn on every edit (no display)
#   tools/preview.sh --shot <layout> <page> [WxH] [theme] [out.png]   offscreen PNG (no display, no lock), then exit
# layout: vortex prism xmcl crit leather      theme: dark (default) | light
set -e
D="$(cd "$(dirname "$0")" && pwd)"
export PATH="$HOME/.local/bin:$HOME/.cargo/bin:$PATH"
command -v slint-viewer >/dev/null || { echo "slint-viewer not found (cargo install slint-viewer --version 1.18.1 --locked --no-default-features --features backend-winit,backend-winit-wayland,backend-winit-x11,renderer-software)"; exit 2; }
if [ "$1" = "--mock" ]; then   # direction mockups (docs/native-ui/directions): --mock <a|b|c> <home|instances|icon> [out.png] [light]
  M="$D/preview/mockups"; [ -f "$D/preview/.cache/mock/a-hero.png" ] || { python3 "$D/preview/gen.py" tree; python3 "$M/art.py"; }
  printf '{"dir":"%s","page":"%s","light":%s}' "$2" "$3" "$([ "$5" = light ] && echo true || echo false)" > "$D/preview/.cache/mock/data.json"
  exec slint-viewer "$M/mock.slint" --component Mock --load-data "$D/preview/.cache/mock/data.json" --style fluent --screenshot "${4:-/tmp/mock-$2-$3.png}" --size 1280x800
fi
if [ "$1" = "--list" ]; then python3 -c "
import sys; sys.path.insert(0,'$D/preview'); import scenes
for l,ps in scenes.LIST.items(): print(l.ljust(8), ' '.join(ps))"; exit 0; fi
SHOT=; WATCH=; [ "$1" = "--shot" ] && { SHOT=1; shift; }; [ "$1" = "--watch" ] && { WATCH=1; SHOT=1; shift; }
L=$1; P=$2; S=${3:-1100x760}; T=${4:-dark}; OUT=$5
[ -n "$L" ] && [ -n "$P" ] || { sed -n 2,7p "$0"; exit 1; }
export PREVIEW_THEME=$T PREVIEW_SIZE=$S
J=$(python3 "$D/preview/gen.py" data "$L" "$P")
APP="$D/preview/.cache/ui/shell.slint"
ARGS=(--component AppWindow --load-data "$J" --style fluent)
if [ -n "$WATCH" ]; then   # PNG rewritten whenever a .slint or scenes.py changes; Read the PNG after each edit
  OUT=${OUT:-/tmp/preview-$L-$P.png}; echo "watching; PNG: $OUT"; last=
  while true; do
    sig=$(stat -c %Y.%s "$D"/../crates/vx-ui/ui/*.slint "$D"/preview/scenes.py | md5sum)
    if [ "$sig" != "$last" ]; then last=$sig; python3 "$D/preview/gen.py" data "$L" "$P" >/dev/null
      slint-viewer "$APP" "${ARGS[@]}" --screenshot "$OUT.tmp.png" --size "$S" 2>&1 | head -5 && mv -f "$OUT.tmp.png" "$OUT" && echo "$(date +%T) $OUT"; fi
    sleep 0.4
  done
fi
if [ -n "$SHOT" ]; then
  exec slint-viewer "$APP" "${ARGS[@]}" --screenshot "${OUT:-/tmp/preview-$L-$P.png}" --size "$S"
fi
W=${S%x*}; H=${S#*x}
export WAYLAND_DISPLAY=${WAYLAND_DISPLAY:-wayland-1}
# keep the derived tree (copies of ui/*.slint, icon stub) in step with ui/ while the viewer runs
( while sleep 0.3; do python3 "$D/preview/gen.py" tree 2>/dev/null; done ) & KEEP=$!
trap 'kill $KEEP 2>/dev/null' EXIT
slint-viewer "$APP" "${ARGS[@]}" --auto-reload & V=$!
# the display lock is held only while the window is floated and sized (the viewer then lives on without it)
flock /tmp/claude-1000/display.lock bash -c '
  for i in $(seq 1 100); do
    a=$(hyprctl clients -j | python3 -c "import json,sys;c=[w for w in json.load(sys.stdin) if w[\"pid\"]==$0];print(c[0][\"address\"] if c else \"\")")
    if [ -n "$a" ]; then
      hyprctl dispatch "hl.dsp.window.float({action=\"enable\", window=\"address:$a\"})" >/dev/null
      hyprctl dispatch "hl.dsp.window.resize({x=$1,y=$2,exact=true,window=\"address:$a\"})" >/dev/null
      hyprctl dispatch "hl.dsp.window.center({window=\"address:$a\"})" >/dev/null
      break
    fi; sleep 0.1
  done' $V "$W" "$H"
wait $V
