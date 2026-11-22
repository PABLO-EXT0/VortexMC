#!/usr/bin/env bash
# Usage: build_appimage.sh <version> <dist dir> <repo root>. Needs appimagetool on PATH and a finished dist/VortexMC folder.
# The window is Slint's software renderer: it talks to the window system (Wayland or X11) and the system fonts directly,
# so the AppImage bundles nothing and needs no GTK or WebKit.
set -euo pipefail
VERSION="$1"; DIST="$2"; ROOT="$3"
APPDIR="$(mktemp -d)/VortexMC.AppDir"
mkdir -p "$APPDIR/usr/bin"
cp -r "$DIST/VortexMC/." "$APPDIR/usr/bin/"
cp "$ROOT/packaging/linux/vortexmc.desktop" "$APPDIR/vortexmc.desktop"
if [ -f "$DIST/VortexMC/assets/vortexmc.png" ]; then ICON="$DIST/VortexMC/assets/vortexmc.png"; else ICON="$ROOT/packaging/icons/vortexmc.png"; fi
cp "$ICON" "$APPDIR/vortexmc.png"
cat > "$APPDIR/AppRun" <<'RUN'
#!/bin/sh
HERE="$(dirname "$(readlink -f "$0")")"
exec "$HERE/usr/bin/VortexMC" "$@"
RUN
chmod +x "$APPDIR/AppRun"
ARCH=x86_64 appimagetool "$APPDIR" "$DIST/VortexMC-${VERSION}-x86_64.AppImage"
