#!/usr/bin/env bash
# Usage: build_appimage.sh <version> <dist dir> <repo root>. Needs appimagetool on PATH and a finished dist/VortexMC folder.
set -euo pipefail
VERSION="$1"; DIST="$2"; ROOT="$3"
APPDIR="$(mktemp -d)/VortexMC.AppDir"
mkdir -p "$APPDIR/usr/bin"
cp -r "$DIST/VortexMC/." "$APPDIR/usr/bin/"
cp "$ROOT/packaging/linux/vortexmc.desktop" "$APPDIR/vortexmc.desktop"
cp "$ROOT/vortexmc/ui/assets/vortexmc.png" "$APPDIR/vortexmc.png"
cat > "$APPDIR/AppRun" <<'RUN'
#!/bin/sh
HERE="$(dirname "$(readlink -f "$0")")"
exec "$HERE/usr/bin/VortexMC" "$@"
RUN
chmod +x "$APPDIR/AppRun"
ARCH=x86_64 appimagetool "$APPDIR" "$DIST/VortexMC-${VERSION}-x86_64.AppImage"
