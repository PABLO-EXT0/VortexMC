#!/bin/bash
# usage: scripts/motion-strip.sh <out-dir> <Route@state,...>
# Captures each tour entry as motion frames (VORTEXMC_UI_MOTION_FRAMES, default 0,60,120,200,320 ms after the
# route change, motion on), then composes <shot>-strip.png (frames side by side) and <shot>.gif per entry with
# scripts/motion_strip.py. Env: VORTEXMC_BIN (default target/release/vortexmc), VORTEXMC_UI_MOTION_FRAMES,
# VORTEXMC_UI_TOUR_MS (default 1500; must be longer than the last frame), SHOTS_TIMEOUT.
# Entries run in order in one app run: the first entry is shot before the settings have loaded.
set -eu
if [ $# -ne 2 ]; then echo "usage: $0 <out-dir> <Route@state,...>" >&2; exit 2; fi
root=$(cd "$(dirname "$0")/.." && pwd)
out=$1
entries=$2
export VORTEXMC_UI_MOTION_FRAMES=${VORTEXMC_UI_MOTION_FRAMES:-0,60,120,200,320}
export VORTEXMC_UI_TOUR_MS=${VORTEXMC_UI_TOUR_MS:-1500}
home=$(mktemp -d "${TMPDIR:-/tmp}/vx-strip-home.XXXXXX")
trap 'rm -rf "$home"' EXIT
export VORTEXMC_HOME="$home"

mkdir -p "$out"
# Frames only: local-shots.sh moves <shot>-tNNN.png files into <out-dir>.
"$root/scripts/local-shots.sh" "$out" "$entries"

# Pillow: the system copy, else a private copy (python3 -I ignores the user site, so --target is used).
lib=""
if ! python3 -I -c 'import PIL' 2>/dev/null; then
  lib="${XDG_CACHE_HOME:-$HOME/.cache}/vx-motion-strip/lib"
  python3 -m pip install --quiet --target "$lib" pillow
fi
python3 -I "$root/scripts/motion_strip.py" ${lib:+--lib "$lib"} "$out"
