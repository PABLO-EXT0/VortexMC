#!/bin/bash
# usage: scripts/local-shots.sh <out-dir> [all | Route@state,Route,...]
# Renders the new UI to PNG on this machine, the same way the CI ui-shots job does
# (VORTEXMC_UI_TOUR under xvfb-run, 1920x1080 window).
#
#   all           every mockup state in /home/user/mockups/Linux (the list below, also in .github/workflows/build.yml)
#   Route@state   one entry; the state picks a fixture or sub-tab (see crates/vx-shell/src/pages/*.rs)
#   Route         the page as a normal visit
#   (no list)     the short CI tour
#
# Each entry becomes <out-dir>/<name>.png. A mockup state is named by its mockup, e.g.
# Settings@37-settings-appearance -> 37-settings-appearance.png; other states keep the route,
# e.g. Home@dropdown-open -> home-dropdown-open.png. The shell names the files the same way
# (shot_name in crates/vx-ui-slint/src/shell.rs).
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
Discover@13-discover-category,Discover@14-discover-source,Discover@15-discover-sort-by,Discover@16-discover-horizon,\
Instances@17-instances-cards,Instances@18-instances-compact,Instances@19-instances-sort,\
Skin@20-skin-catalog,Skin@21-skin-my-skins,Skin@22-skin-capes,\
Accounts@23-accounts-3-players,Accounts@24-accounts-20-players,Horizon@25-horizon,\
Instance@26-northstar-overview,Instance@27-northstar-mods,Instance@28-northstar-resource-packs,\
Instance@29-northstar-shaders,Instance@30-northstar-build-profile,Instance@31-northstar-worlds,\
Instance@32-northstar-screenshots,Instance@33-northstar-servers,Instance@34-northstar-backups,\
Instance@35-northstar-diagnostics,Instance@36-northstar-settings,\
Settings@37-settings-appearance,Settings@38-settings-wallpapers,Settings@39-settings-presets,\
Settings@40-settings-interface,Settings@41-settings-home-startup,Settings@42-settings-motion-sound,\
Settings@43-settings-launcher,Settings@44-settings-java,Settings@45-settings-downloads,\
Settings@46-settings-storage,Settings@47-settings-security-privacy,Settings@48-settings-updates,\
Settings@49-settings-about,Instance@50-northstar-ignored-warnings,Settings@51-settings-tab-order,\
Settings@52-settings-audit-log,Settings@53-settings-usage,Instance@54-northstar-mod-information"
CI_STATES="Home,Home@dropdown-open,Discover,Instances,Skin,Accounts,Horizon,Settings,Downloads@05-downloads,Notifications@06-notifications"

case "${2:-}" in
  all) routes=$ALL_STATES ;;
  "") routes=$CI_STATES ;;
  *) routes=$2 ;;
esac

root=$(cd "$(dirname "$0")/.." && pwd)
bin=${VORTEXMC_BIN:-$root/target/release/vortexmc}
tour_ms=${VORTEXMC_UI_TOUR_MS:-2000}
timeout_s=${SHOTS_TIMEOUT:-900}
if [ ! -x "$bin" ]; then
  echo "missing $bin; build it with: cargo +1.100.0 build --release --locked -p vx-shell --bin vortexmc" >&2
  exit 1
fi
command -v xvfb-run >/dev/null || { echo "missing xvfb-run; sudo apt-get install -y xvfb" >&2; exit 1; }

mkdir -p "$out"
tmp=$(mktemp -d "${TMPDIR:-/tmp}/vx-shots.XXXXXX")
trap 'rm -rf "$tmp"' EXIT

# The app writes <name>.png into the tour dir; the window is fixed to 1920x1080 inside the app.
cd "$(dirname "$bin")"
VORTEXMC_UI_TOUR="$routes" \
VORTEXMC_UI_TOUR_DIR="$tmp" \
VORTEXMC_UI_TOUR_MS="$tour_ms" \
  timeout "$timeout_s" xvfb-run -a -s "-screen 0 1920x1080x24" "$bin" || true

# Same naming rule as shot_name() in crates/vx-ui-slint/src/shell.rs.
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
  safe=$(echo "$safe" | sed 's#[/:]#-#g')
  if [ -f "$tmp/$safe.png" ]; then
    mv -f "$tmp/$safe.png" "$out/$safe.png"
    count=$((count + 1))
  else
    echo "no shot for '$name' (expected $safe.png)" >&2
    missing=$((missing + 1))
  fi
done
echo "wrote $count PNG(s) to $out ($missing missing)"
[ "$missing" -eq 0 ] && [ "$count" -gt 0 ]
