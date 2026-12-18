#!/usr/bin/env bash
# VortexMC installer for Linux. Installs the system libraries the AppImage uses, downloads the latest release and adds
# it to the app menu. Everything goes in your home folder; sudo is used only for the distribution packages.
#
#   curl -fsSL https://raw.githubusercontent.com/PABLO-EXT0/VortexMC-releases/main/install.sh | bash
#   ... | bash -s -- --uninstall        remove VortexMC (your instances and worlds in ~/.local/share/vortexmc stay)
#
# VORTEXMC_APPIMAGE=/path/to/file.AppImage installs a local file instead of downloading (for testing a build).
set -euo pipefail

REPO="PABLO-EXT0/VortexMC-releases"
BIN_DIR="$HOME/.local/bin"
APPIMAGE="$BIN_DIR/VortexMC.AppImage"
DESKTOP="$HOME/.local/share/applications/vortexmc.desktop"
ICON="$HOME/.local/share/icons/hicolor/256x256/apps/vortexmc.png"

say()  { printf '\033[1;35m==>\033[0m %s\n' "$*"; }
fail() { printf '\033[1;31merror:\033[0m %s\n' "$*" >&2; exit 1; }

if [ "${1:-}" = "--uninstall" ]; then
    rm -f "$APPIMAGE" "$BIN_DIR/vortexmc" "$DESKTOP" "$ICON"
    say "VortexMC removed. Your data is still in ~/.local/share/vortexmc (delete it yourself if you want)."
    exit 0
fi

[ "$(uname -s)" = "Linux" ] || fail "This script is for Linux. On Windows, run in PowerShell: irm https://raw.githubusercontent.com/PABLO-EXT0/VortexMC-releases/main/install.ps1 | iex"
[ "$(uname -m)" = "x86_64" ] || fail "VortexMC is built for x86_64 only (this machine is $(uname -m))."
command -v curl >/dev/null || fail "curl is required."
SUDO=""; [ "$(id -u)" -ne 0 ] && SUDO="sudo"

# The libraries the window needs (it draws itself: no GTK or WebKit) and FUSE 2 (to run an AppImage).
. /etc/os-release 2>/dev/null || true
ids=" ${ID:-} ${ID_LIKE:-} "
say "Installing system libraries (FUSE, fonts, keyboard, D-Bus)..."
if command -v pacman >/dev/null && [[ $ids == *" arch "* || $ids == *" archlinux "* || -f /etc/arch-release ]]; then
    $SUDO pacman -S --needed --noconfirm fuse2 dbus fontconfig libxkbcommon libxkbcommon-x11
elif command -v apt-get >/dev/null; then
    $SUDO apt-get update -q
    fuse=libfuse2t64; apt-cache show libfuse2t64 >/dev/null 2>&1 || fuse=libfuse2
    $SUDO apt-get install -y -q "$fuse" libdbus-1-3 libfontconfig1 libxkbcommon0 libxkbcommon-x11-0
elif command -v dnf >/dev/null; then
    $SUDO dnf install -y fuse-libs dbus-libs fontconfig libxkbcommon libxkbcommon-x11
elif command -v zypper >/dev/null; then
    $SUDO zypper --non-interactive install libfuse2 libdbus-1-3 fontconfig libxkbcommon0 libxkbcommon-x11-0
else
    say "Unknown package manager. Install these yourself: FUSE 2, libdbus, fontconfig"
    say "and libxkbcommon (with its X11 part). Continuing."
fi

mkdir -p "$BIN_DIR" "$(dirname "$DESKTOP")" "$(dirname "$ICON")"
tmp="$(mktemp -d)"; trap 'rm -rf "$tmp"' EXIT
if [ -n "${VORTEXMC_APPIMAGE:-}" ]; then
    cp "$VORTEXMC_APPIMAGE" "$tmp/VortexMC.AppImage"
else
    say "Finding the latest release..."
    release="$(curl -fsSL "https://api.github.com/repos/$REPO/releases/latest")" || fail "Could not reach GitHub to find the latest release."
    # The url, digest and browser_download_url fields of the release's assets, one per line, in order.
    fields="$(printf '%s' "$release" | grep -oE '"(url|digest|browser_download_url)": *"[^"]*"')"
    url="$(printf '%s\n' "$fields" | grep -o '"browser_download_url": *"[^"]*x86_64\.AppImage"' | head -n1 | sed 's/.*"\(https[^"]*\)"/\1/')"
    [ -n "$url" ] || fail "No AppImage found in the latest release of $REPO."
    # GitHub publishes each asset's checksum as "sha256:<hex>" (the same check install.ps1 makes). Fail closed without it.
    sha="$(printf '%s\n' "$fields" | awk -v u="\"$url\"" '
        /^"url"/ && /\/releases\/assets\// { d = "" }
        /^"digest": *"sha256:/ { d = $0; sub(/.*sha256:/, "", d); sub(/".*$/, "", d) }
        /^"browser_download_url"/ && index($0, u) { print d; exit }')"
    [[ $sha =~ ^[0-9a-f]{64}$ ]] || fail "The latest release has no sha256 checksum for $(basename "$url"), so the download can't be verified."
    command -v sha256sum >/dev/null || command -v shasum >/dev/null || fail "sha256sum or shasum is required to verify the download."
    say "Downloading $(basename "$url")..."
    curl -fL --progress-bar -o "$tmp/VortexMC.AppImage" "$url"
    if command -v sha256sum >/dev/null; then got="$(sha256sum "$tmp/VortexMC.AppImage" | cut -d' ' -f1)"
    else got="$(shasum -a 256 "$tmp/VortexMC.AppImage" | cut -d' ' -f1)"; fi
    [ "$got" = "$sha" ] || fail "The download does not match its checksum. Try again."
fi
chmod +x "$tmp/VortexMC.AppImage"
mv -f "$tmp/VortexMC.AppImage" "$APPIMAGE"          # one file the launcher's updater can replace in place
ln -sf "$APPIMAGE" "$BIN_DIR/vortexmc"

# Icon from inside the AppImage (no FUSE needed for this).
(cd "$tmp" && "$APPIMAGE" --appimage-extract vortexmc.png >/dev/null 2>&1 && cp squashfs-root/vortexmc.png "$ICON") || true
cat > "$DESKTOP" <<EOF
[Desktop Entry]
Type=Application
Name=VortexMC
Comment=A modern Minecraft launcher
Exec="$APPIMAGE" %u
Icon=vortexmc
Categories=Game;
Terminal=false
StartupWMClass=VortexMC
EOF
command -v update-desktop-database >/dev/null && update-desktop-database "$(dirname "$DESKTOP")" >/dev/null 2>&1 || true

say "VortexMC is installed. Open it from your app menu, or run: vortexmc"
case ":$PATH:" in *":$BIN_DIR:"*) ;; *) say "(Add $BIN_DIR to your PATH to use the 'vortexmc' command.)";; esac
