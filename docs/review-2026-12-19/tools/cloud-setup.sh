set -x
(sudo -n true 2>/dev/null && S=sudo) || S=""
$S apt-get update -qq
$S apt-get install -y -qq libdbus-1-dev libfontconfig1-dev libxkbcommon-dev libwayland-dev gcc-mingw-w64-x86-64 libxkbcommon-x11-0 xvfb xdotool imagemagick x11-utils >/dev/null
rustup toolchain install 1.100.0 --profile minimal -c rustfmt,clippy -t x86_64-pc-windows-gnu
cd /home/user/VortexMC
export CARGO_INCREMENTAL=0
cargo +1.100.0 build --release -p vx-shell --locked 2>&1 | tail -5
echo SETUP_DONE
