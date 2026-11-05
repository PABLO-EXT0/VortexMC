#!/usr/bin/env bash
# Usage: build_appimage.sh <version> <dist dir> <repo root>. Needs appimagetool on PATH and a finished dist/VortexMC folder.
set -euo pipefail
VERSION="$1"; DIST="$2"; ROOT="$3"
APPDIR="$(mktemp -d)/VortexMC.AppDir"
mkdir -p "$APPDIR/usr/bin"
cp -r "$DIST/VortexMC/." "$APPDIR/usr/bin/"
cp "$ROOT/packaging/linux/vortexmc.desktop" "$APPDIR/vortexmc.desktop"
cp "$ROOT/vortexmc/ui/assets/vortexmc.png" "$APPDIR/vortexmc.png"

# WebKitGTK starts helper programs (WebKitNetworkProcess, WebKitWebProcess, the injected bundle) from a directory compiled
# into libwebkit2gtk, e.g. /usr/lib/x86_64-linux-gnu/webkit2gtk-4.1 on Debian/Ubuntu. Other distributions keep them
# elsewhere, so the window crashes there. Bundle the helpers and rewrite that path to a same-length relative one
# ("/usr" -> "././"); AppRun then starts in the AppDir so the relative path resolves inside the AppImage.
WEBKIT_LIB="$(find "$APPDIR/usr/bin" -name 'libwebkit2gtk-4.1.so*' -type f | head -n1)"
WEBKIT_DIR="$(dirname "$(find /usr/lib /usr/libexec -path '*webkit2gtk-4.1/WebKitNetworkProcess' 2>/dev/null | head -n1)")"
if [ -z "$WEBKIT_LIB" ] || [ "$WEBKIT_DIR" = "." ]; then
    echo "WebKitGTK 4.1 library or helper programs not found: install gir1.2-webkit2-4.1 / webkit2gtk-4.1." >&2; exit 1
fi
case "$WEBKIT_DIR" in /usr/*) ;; *) echo "Unexpected WebKit helper path $WEBKIT_DIR" >&2; exit 1 ;; esac
mkdir -p "$APPDIR/${WEBKIT_DIR#/usr/}"
cp -a "$WEBKIT_DIR/WebKitNetworkProcess" "$WEBKIT_DIR/WebKitWebProcess" "$WEBKIT_DIR/injected-bundle" "$APPDIR/${WEBKIT_DIR#/usr/}/"
[ -e "$WEBKIT_DIR/WebKitGPUProcess" ] && cp -a "$WEBKIT_DIR/WebKitGPUProcess" "$APPDIR/${WEBKIT_DIR#/usr/}/"
python3 - "$WEBKIT_LIB" "$WEBKIT_DIR" <<'PY'
import sys
lib, old, new = sys.argv[1], sys.argv[2].encode(), ("././" + sys.argv[2][4:]).encode()
assert len(old) == len(new), (old, new)
data = open(lib, "rb").read()
count = data.count(old)
if not count:
    sys.exit(f"{old!r} not found in {lib}")
open(lib, "wb").write(data.replace(old, new))
print(f"patched {count} WebKit helper path(s) in {lib}")
PY

cat > "$APPDIR/AppRun" <<'RUN'
#!/bin/sh
HERE="$(dirname "$(readlink -f "$0")")"
cd "$HERE" || exit 1          # WebKit's helper path is relative to here (see build_appimage.sh); $OWD keeps the caller's dir
exec "$HERE/usr/bin/VortexMC" "$@"
RUN
chmod +x "$APPDIR/AppRun"
ARCH=x86_64 appimagetool "$APPDIR" "$DIST/VortexMC-${VERSION}-x86_64.AppImage"
