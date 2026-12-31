#!/usr/bin/env bash
set -euo pipefail

abi="${1:-arm64-v8a}"
case "$abi" in arm64-v8a) target=aarch64 ;; x86_64) target=x86_64 ;; *) exit 2 ;; esac
ANDROID_DIR="$(cd "$(dirname "$0")/.." && pwd)"
NDK="${ANDROID_NDK_HOME:-/opt/android-ndk}"
CLANG="$NDK/toolchains/llvm/prebuilt/linux-x86_64/bin/${target}-linux-android28-clang"
OUT="$ANDROID_DIR/app/src/main/jniLibs/$abi/libvortex_jvm.so"

if [[ ! -x "$CLANG" ]]; then
  echo "Android NDK clang not found: $CLANG" >&2
  exit 1
fi
mkdir -p "$(dirname "$OUT")"
"$CLANG" -shared -fPIC -O2 -Wall -Wextra -Werror \
  -Wl,-z,relro,-z,now -Wl,-z,max-page-size=16384 -Wl,--no-undefined \
  "$ANDROID_DIR/jvm/vortex_jvm.c" -ldl -o "$OUT"
file "$OUT"
"$CLANG" -shared -fPIC -O2 -Wl,-z,max-page-size=16384 -Wl,--no-undefined \
  "$ANDROID_DIR/jvm/surface.c" -lEGL -landroid -llog -ldl -lm -o "$(dirname "$OUT")/libpojavexec.so"
