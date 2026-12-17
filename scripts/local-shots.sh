#!/bin/bash
# usage: scripts/local-shots.sh <out-dir> [route,route,...]
# Renders the new UI to PNG on this machine, the same way the CI ui-shots job does
# (VORTEXMC_UI_TOUR under xvfb-run, 1920x1080 window). Each route becomes <out-dir>/<route>.png,
# with "@" and "/" in the name turned into "-", e.g. Home@dropdown-open -> home-dropdown-open.png.
# Without a route list, the CI tour runs. Env overrides: VORTEXMC_BIN (default target/release/vortexmc),
# VORTEXMC_UI_TOUR_MS (default 2000; the timer must be longer than the slowest page's first paint),
# SHOTS_TIMEOUT (seconds, default 600).
set -eu
if [ $# -lt 1 ]; then echo "usage: $0 <out-dir> [route,route,...]" >&2; exit 2; fi
out=$1
routes=${2:-Home,Home@dropdown-open,Discover,Instances,Skin,Accounts,Horizon,Settings,Downloads@05-downloads,Notifications@06-notifications}
root=$(cd "$(dirname "$0")/.." && pwd)
bin=${VORTEXMC_BIN:-$root/target/release/vortexmc}
tour_ms=${VORTEXMC_UI_TOUR_MS:-2000}
timeout_s=${SHOTS_TIMEOUT:-600}
if [ ! -x "$bin" ]; then
  echo "missing $bin; build it with: cargo +1.100.0 build --release --locked -p vx-shell --bin vortexmc" >&2
  exit 1
fi
for tool in xvfb-run; do
  command -v "$tool" >/dev/null || { echo "missing $tool; sudo apt-get install -y xvfb" >&2; exit 1; }
done

mkdir -p "$out"
tmp=$(mktemp -d "${TMPDIR:-/tmp}/vx-shots.XXXXXX")
trap 'rm -rf "$tmp"' EXIT

# The app writes NN-<route>.png into the tour dir; the window is fixed to 1920x1080 inside the app.
cd "$(dirname "$bin")"
VORTEXMC_UI_TOUR="$routes" \
VORTEXMC_UI_TOUR_DIR="$tmp" \
VORTEXMC_UI_TOUR_MS="$tour_ms" \
  timeout "$timeout_s" xvfb-run -a -s "-screen 0 1920x1080x24" "$bin"

count=0
IFS=',' read -ra list <<< "$routes"
i=0
for name in "${list[@]}"; do
  name=$(echo "$name" | xargs)
  [ -n "$name" ] || continue
  i=$((i + 1))
  safe=$(echo "$name" | tr '[:upper:]' '[:lower:]' | sed 's#[/:@]#-#g')
  src=$(printf '%s/%02d-%s.png' "$tmp" "$i" "$safe")
  if [ -f "$src" ]; then
    mv -f "$src" "$out/$safe.png"
    count=$((count + 1))
  else
    echo "no shot for route '$name' (expected $(basename "$src"))" >&2
  fi
done
echo "wrote $count PNG(s) to $out"
[ "$count" -gt 0 ]
