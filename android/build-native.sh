#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/native"
export ANDROID_HOME="${ANDROID_HOME:-$HOME/Android/Sdk}"
export ANDROID_SDK_ROOT="$ANDROID_HOME"
export ANDROID_NDK_HOME="${ANDROID_NDK_HOME:-/opt/android-ndk}"
export JAVA_HOME="${JAVA_HOME:-$(dirname "$(dirname "$(readlink -f "$(command -v javac)")")")}"
export PATH="$ANDROID_NDK_HOME/toolchains/llvm/prebuilt/linux-x86_64/bin:$PATH"

profile=debug
target=""
for arg in "$@"; do
  case "$arg" in
    --release) profile=release ;;
    --debug) profile=debug ;;
    aarch64-linux-android|x86_64-linux-android) target="$arg" ;;
    *) echo "Usage: $0 [--release] [aarch64-linux-android|x86_64-linux-android]" >&2; exit 2 ;;
  esac
done
target="${target:-aarch64-linux-android}"
case "$target" in
  aarch64-linux-android) abi=arm64-v8a ;;
  x86_64-linux-android) abi=x86_64 ;;
esac

export "CARGO_TARGET_$(echo "$target" | tr 'a-z-' 'A-Z_')_LINKER=${target}28-clang"
export "CC_${target//-/_}=${target}28-clang" "CXX_${target//-/_}=${target}28-clang++" "AR_${target//-/_}=llvm-ar"

if [[ "$profile" == release ]]; then
  cargo build --release --locked --target "$target" -j "${CARGO_BUILD_JOBS:-2}"
else
  cargo build --locked --target "$target" -j "${CARGO_BUILD_JOBS:-2}"
fi
install -Dm755 "target/$target/$profile/libvortex_android.so" "../app/src/main/jniLibs/$abi/libvortex_android.so"
# The unstripped copy remains in Cargo's target directory for debugging.
llvm-strip --strip-unneeded "../app/src/main/jniLibs/$abi/libvortex_android.so"
