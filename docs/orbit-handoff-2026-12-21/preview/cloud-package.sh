#!/usr/bin/env bash
set -euo pipefail
cd /workspace
bin=$1
root=$PWD/VortexMC
pkg=$PWD/delivery
app=$pkg/VortexMC
export PATH="$PWD/tools/pkgbin:$PATH"
export TMPDIR=/workspace/scratch
mkdir -p "$app"/{assets,scripts,crates/vx-home/assets}
strip --strip-all -o "$app/vortexmc-native" "$bin"
install -m 755 tools/preview-run "$app/VortexMC"
install -m 755 "$root/scripts/seed-fixture-home.sh" "$app/scripts/"
cp -r "$root/crates/vx-home/assets/wallpapers" "$app/crates/vx-home/assets/"
cp "$root/packaging/icons/"vortexmc.{ico,png} "$app/assets/"
cp -r "$root"/{LICENSE,THIRD_PARTY_LICENSES,THIRD_PARTY_LICENSES.md} "$app/"
git -C VortexMC rev-parse HEAD > "$app/SOURCE-COMMIT"
chmod u+x "$app/vortexmc-native"
bash "$root/packaging/linux/build_appimage.sh" "Atlas-preview" "$pkg" "$root"
"$pkg/VortexMC-Atlas-preview-x86_64.AppImage" --appimage-extract-and-run --help
