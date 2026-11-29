#!/usr/bin/env bash
# One command: packaging/flatpak/build.sh
# Makes dist/flatpak/repo (an OSTree repository) and dist/flatpak/VortexMC-<version>-x86_64.flatpak.
# Needs flatpak, git, cargo, and the user installs listed in README.md. Signs and uploads nothing.
set -euo pipefail
ID=space.vortexmc.VortexMC
HERE="$(cd "$(dirname "$0")" && pwd)"
ROOT="$(cd "$HERE/../.." && pwd)"
OUT="$ROOT/dist/flatpak"
VERSION="$(sed -n '/^\[workspace.package\]/,/^version/s/^version *= *"\(.*\)"/\1/p' "$ROOT/Cargo.toml")"
DATE="$(git -C "$ROOT" log -1 --format=%cs)"

# A fresh stage each time: the tracked files as they are in the working tree, plus every crate (the build is offline).
rm -rf "$OUT/stage"
mkdir -p "$OUT/stage/src"
(cd "$ROOT" && git ls-files -z --cached --others --exclude-standard -- . ':!graphify-out' \
  | tar --null -T - -cf -) | tar -xf - -C "$OUT/stage/src"
cp "$HERE/$ID.yml" "$OUT/stage/"
# JOBS=1 packaging/flatpak/build.sh when memory is short
sed -i "s/ -j 2$/ -j ${JOBS:-2}/" "$OUT/stage/$ID.yml"
sed -i "s/@VERSION@/$VERSION/; s/@DATE@/$DATE/" "$OUT/stage/src/packaging/flatpak/$ID.metainfo.xml"
# no --quiet: it would also swallow the config lines cargo prints
(cd "$OUT/stage/src" && cargo vendor --locked vendor >> .cargo/config.toml)

# --disable-rofiles-fuse: works without FUSE access. The build cache stays in dist/flatpak/state.
flatpak run org.flatpak.Builder --user --force-clean --disable-rofiles-fuse \
  --state-dir="$OUT/state" --repo="$OUT/repo" "$OUT/build" "$OUT/stage/$ID.yml"

BUNDLE="$OUT/VortexMC-$VERSION-x86_64.flatpak"
flatpak build-bundle --runtime-repo=https://dl.flathub.org/repo/flathub.flatpakrepo \
  "$OUT/repo" "$BUNDLE" "$ID" master

echo
echo "Repository: $OUT/repo"
echo "Bundle:     $BUNDLE ($(du -h "$BUNDLE" | cut -f1))"
