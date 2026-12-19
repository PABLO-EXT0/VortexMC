#!/bin/bash
# usage: scripts/local-shots.sh <out-dir> [all | live | Route@state,Route,...]
# Renders the new UI to PNG on this machine, the same way the CI ui-shots job does
# (VORTEXMC_UI_TOUR under xvfb-run, a 1920x1080 window at scale 1; Xvfb is 2560x1440 so the window fits).
#
#   all           every mockup state in /home/user/mockups/Linux (the list below, also in .github/workflows/build.yml)
#   live          the live (non-tour) routes against a seeded fake data home (scripts/seed-fixture-home.sh):
#                 Home, Instances, Northstar's Overview/Content/Saves/Diagnostics/Settings, Discover, Skin,
#                 Accounts, Horizon, Settings. Nothing is fetched: the home is offline, the account is "Pablo".
#   Route@state   one entry; the state picks a fixture or sub-tab (see crates/vx-ui-pages and vx-ui-shell)
#   Route         the page as a normal visit
#   (no list)     the short CI tour
#
# Motion frames: VORTEXMC_UI_MOTION_FRAMES="0,60,120,200,320" (ms) keeps motion on and saves one frame per
# offset after each entry's route change as <out-dir>/<name>-t060.png (scripts/motion-strip.sh builds strips).
# VORTEXMC_UI_TOUR_MS must be longer than the last offset.
#
# Each entry becomes <out-dir>/<name>.png. A mockup state is named by its mockup, e.g.
# Settings@37-settings-appearance -> 37-settings-appearance.png; other states keep the route,
# e.g. Home@dropdown-open -> home-dropdown-open.png. The shell names the files the same way
# (shot_name in crates/vx-ui-shell/src/lib.rs).
# Env overrides: VORTEXMC_BIN (default target/release/vortexmc), VORTEXMC_UI_TOUR_MS (default 2000;
# the timer must be longer than the slowest page's first paint), SHOTS_TIMEOUT (seconds, default 900).
set -eu
if [ $# -lt 1 ]; then echo "usage: $0 <out-dir> [all | route@state,...]" >&2; exit 2; fi
out=$1

# Every Linux mockup (01..54), in mockup order. 08 (close button hover) is not a tour state: the tour
# has no hover control, so it is left out and listed as skipped in docs/ui-handoff notes.
ALL_STATES="Home@01-home-bookshelf,Home@02-home-cherry-dusk,Home@03-home-aurora,Home@04-home-choose-instance,\
Downloads@05-downloads,Notifications@06-notifications,Home@07-home-maximized,\
Discover@09-discover,Discover@10-discover-content,Discover@11-discover-loader,Discover@12-discover-minecraft,\
Discover@13-discover-category,Discover@14-discover-source,Discover@15-discover-sort-by,Discover@16-discover-horizon,Discover@55-discover-modpack-review,Discover@end-of-results,\
Instances@17-instances-cards,Instances@18-instances-compact,Instances@19-instances-sort,\
Skin@20-skin-catalog,Skin@21-skin-my-skins,Skin@22-skin-capes,\
Accounts@23-accounts-3-players,Accounts@24-accounts-20-players,Horizon@25-horizon,Horizon@scrolled-bottom,\
Instance@26-northstar-overview,Instance@27-northstar-mods,Instance@28-northstar-resource-packs,\
Instance@29-northstar-shaders,Instance@30-northstar-build-profile,Instance@31-northstar-worlds,\
Instance@32-northstar-screenshots,Instance@33-northstar-servers,Instance@34-northstar-backups,\
Instance@35-northstar-diagnostics,Instance@36-northstar-settings,\
Settings@37-settings-appearance,Settings@38-settings-wallpapers,Settings@39-settings-presets,\
Settings@40-settings-interface,Settings@41-settings-home-startup,Settings@42-settings-motion-sound,\
Settings@43-settings-launcher,Settings@44-settings-java,Settings@45-settings-downloads,\
Settings@46-settings-storage,Settings@47-settings-security-privacy,Settings@48-settings-updates,\
Settings@49-settings-about,Instance@50-northstar-ignored-warnings,Settings@51-settings-tab-order,\
Settings@52-settings-audit-log,Settings@53-settings-usage,Instance@54-northstar-mod-information,\
Servers@empty,Servers@two-servers,Servers@running,Servers@detail,Motion@lab,Controls@gallery"
# Live routes (no @state). instance=<id>/<tab> opens the seeded Northstar instance (id horizon-7f3a21).
LIVE_STATES="Home,Instances,instance=horizon-7f3a21/overview,instance=horizon-7f3a21/content,\
instance=horizon-7f3a21/saves,instance=horizon-7f3a21/diagnostics,instance=horizon-7f3a21/settings,\
Discover,Skin,Accounts,Horizon,Settings"
CI_STATES="Home,Home@dropdown-open,Discover,Instances,Skin,Accounts,Horizon,Settings,Downloads@05-downloads,Notifications@06-notifications"

fixture_home=""
case "${2:-}" in
  all) routes=$ALL_STATES ;;
  live) routes=$LIVE_STATES ;;
  "") routes=$CI_STATES ;;
  *) routes=$2 ;;
esac

root=$(cd "$(dirname "$0")/.." && pwd)
bin=${VORTEXMC_BIN:-$root/target/release/vortexmc}
tour_ms=${VORTEXMC_UI_TOUR_MS:-2000}
motion=${VORTEXMC_UI_MOTION_FRAMES:-}
last_frame=0
if [ -n "$motion" ]; then
  for ms in ${motion//,/ }; do
    [[ "$ms" =~ ^[0-9]+$ ]] || { echo "VORTEXMC_UI_MOTION_FRAMES: '$ms' is not a number of ms" >&2; exit 2; }
    [ "$((10#$ms))" -gt "$last_frame" ] && last_frame=$((10#$ms))
  done
  [ "$tour_ms" -gt "$last_frame" ] || { echo "VORTEXMC_UI_TOUR_MS ($tour_ms) must be longer than the last frame ($last_frame ms)" >&2; exit 2; }
fi
timeout_s=${SHOTS_TIMEOUT:-900}
if [ ! -x "$bin" ]; then
  echo "missing $bin; build it with: cargo +1.100.0 build --release --locked -p vx-shell --bin vortexmc" >&2
  exit 1
fi
command -v xvfb-run >/dev/null || { echo "missing xvfb-run; sudo apt-get install -y xvfb" >&2; exit 1; }

mkdir -p "$out"
tmp=$(mktemp -d "${TMPDIR:-/tmp}/vx-shots.XXXXXX")
trap 'rm -rf "$tmp"' EXIT
if [ "${2:-}" = live ]; then
  # The live routes read the data home: a seeded fake one, never the user's real home.
  fixture_home="$tmp/home"
  "$root/scripts/seed-fixture-home.sh" "$fixture_home" >/dev/null
  export VORTEXMC_HOME="$fixture_home"
fi

# The app writes <name>.png into the tour dir; the window is fixed to 1920x1080 inside the app.
cd "$(dirname "$bin")"
VORTEXMC_UI_TOUR="$routes" \
VORTEXMC_UI_TOUR_DIR="$tmp" \
VORTEXMC_UI_TOUR_MS="$tour_ms" \
  timeout "$timeout_s" xvfb-run -a -s "-screen 0 2560x1440x24" "$bin" || true

# Same naming rule as shot_name() in crates/vx-ui-shell/src/lib.rs.
count=0
missing=0
IFS=',' read -ra list <<< "$routes"
for name in "${list[@]}"; do
  name=$(echo "$name" | xargs)
  [ -n "$name" ] || continue
  lower=$(echo "$name" | tr '[:upper:]' '[:lower:]')
  if [[ "$lower" == *@* ]]; then
    route=${lower%%@*}
    state=${lower#*@}
    if [[ "$state" =~ ^[0-9] ]]; then safe=$state; else safe=$route-$state; fi
  else
    safe=$lower
  fi
  safe=$(echo "$safe" | sed 's#[/:=]#-#g')
  if [ -n "$motion" ]; then
    # One frame per offset; a frame the app did not write is missing.
    for ms in ${motion//,/ }; do
      frame=$(printf '%s-t%03d.png' "$safe" "$((10#$ms))")
      if [ -f "$tmp/$frame" ]; then
        mv -f "$tmp/$frame" "$out/$frame"
        count=$((count + 1))
      else
        echo "no frame $ms ms for '$name' (expected $frame)" >&2
        missing=$((missing + 1))
      fi
    done
  elif [ -f "$tmp/$safe.png" ]; then
    mv -f "$tmp/$safe.png" "$out/$safe.png"
    count=$((count + 1))
  else
    echo "no shot for '$name' (expected $safe.png)" >&2
    missing=$((missing + 1))
  fi
done
echo "wrote $count PNG(s) to $out ($missing missing)"
[ "$missing" -eq 0 ] && [ "$count" -gt 0 ]
