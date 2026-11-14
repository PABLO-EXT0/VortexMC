#!/usr/bin/env bash
# Usage: build_appimage.sh <version> <dist dir> <repo root>. Needs appimagetool on PATH and a finished dist/VortexMC folder.
# The executable links the system's GTK 3 and WebKitGTK 4.1 (wry); nothing of them is bundled, so the window uses the
# user's GPU stack. Users need them installed (webkit2gtk-4.1 on Arch/Fedora, libwebkit2gtk-4.1-0 on Debian/Ubuntu).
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
