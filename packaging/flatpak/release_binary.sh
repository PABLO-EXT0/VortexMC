#!/usr/bin/env bash
# packaging/flatpak/release_binary.sh <dir>
# Puts the published release's Linux binary for this checkout's version at <dir>/vortexmc, after checking update.json's
# signature (the launcher's own update key) and the AppImage's SHA-256. Needs curl, openssl, jq.
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
mkdir -p "$1"
cd "$1"
V="$(sed -n '/^\[workspace.package\]/,/^version/s/^version *= *"\(.*\)"/\1/p' "$ROOT/Cargo.toml")"
KEY="$(sed -n 's/^pub const UPDATE_PUBLIC_KEY: &str = "\(.*\)";/\1/p' "$ROOT/crates/vx-core/src/release_info.rs")"
URL="https://github.com/PABLO-EXT0/VortexMC-releases/releases/download/v$V"
curl -fsSL --retry 3 -O "$URL/update.json" -O "$URL/update.json.sig"
# a raw ed25519 key becomes a PEM public key behind this fixed DER header
{ echo "-----BEGIN PUBLIC KEY-----"
  { printf '\x30\x2a\x30\x05\x06\x03\x2b\x65\x70\x03\x21\x00'; base64 -d <<<"$KEY"; } | base64 -w0; echo
  echo "-----END PUBLIC KEY-----"; } > update.pem
base64 -d update.json.sig > update.sig.bin
openssl pkeyutl -verify -pubin -inkey update.pem -rawin -in update.json -sigfile update.sig.bin
[ "$(jq -r .version update.json)" = "$V" ] || { echo "update.json is not for $V" >&2; exit 1; }
NAME="$(jq -er '.assets["linux-x64"].name' update.json)"
SHA="$(jq -er '.assets["linux-x64"].sha256' update.json)"
curl -fsSL --retry 3 -o app.AppImage "$URL/$NAME"
sha256sum -c <<<"$SHA  app.AppImage"
chmod +x app.AppImage
./app.AppImage --appimage-extract > /dev/null
BIN=squashfs-root/usr/bin/VortexMC   # the name packaging/linux/build_appimage.sh's AppRun starts
cp "$BIN" vortexmc
