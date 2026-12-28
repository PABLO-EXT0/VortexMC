#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"
export ANDROID_HOME="${ANDROID_HOME:-$HOME/Android/Sdk}"
export ANDROID_SDK_ROOT="$ANDROID_HOME"
abi="${1:-arm64-v8a}"
case "$abi" in
  arm64-v8a) target=aarch64-linux-android ;;
  x86_64) target=x86_64-linux-android ;;
  *) echo "Use arm64-v8a or x86_64" >&2; exit 2 ;;
esac
python3 jvm/components.py "$abi"
./jvm/build.sh "$abi"
./build-native.sh "$target"
gradle --no-daemon -PvortexAbi="$abi" :app:assembleDebug
src=app/build/outputs/apk/debug/app-debug.apk
tools="$ANDROID_HOME/build-tools/36.0.0"
"$tools/apksigner" verify "$src"
unzip -Z1 "$src" | grep -Fx "lib/$abi/libvortex_android.so"
mkdir -p build
cp "$src" "build/VortexMC-0.3.7-dev-$abi.apk"
sha256sum "build/VortexMC-0.3.7-dev-$abi.apk"
