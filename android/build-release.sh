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

version="${2:-$(sed -n '/^\[workspace.package\]/,/^\[/{s/^version *= *"\(.*\)"/\1/p}' ../Cargo.toml)}"
test -n "$version" || { echo "Missing version in Cargo.toml" >&2; exit 1; }
IFS='.' read -r maj min pat <<< "${version%%-*}"
version_code="${3:-$((10#$maj * 10000 + 10#$min * 100 + 10#$pat))}"

python3 jvm/components.py "$abi"
./jvm/build.sh "$abi"
./build-native.sh --release "$target"

if [[ "$abi" == arm64-v8a && -f horizon/staged/libhorizon_android.so ]]; then
  mkdir -p "app/src/main/jniLibs/$abi" app/build/generated/gameComponents/licenses/starling
  cp horizon/staged/libhorizon_android.so "app/src/main/jniLibs/$abi/"
  cp horizon/staged/engine-data.zip app/build/generated/gameComponents/
  cp horizon/staged/LICENSE horizon/staged/THIRD_PARTY_NOTICES.md horizon/staged/source-revision.txt app/build/generated/gameComponents/licenses/starling/
fi

gradle_args=(
  --no-daemon
  "-PvortexAbi=$abi"
  "-PvortexVersion=$version"
  "-PvortexVersionCode=$version_code"
)
if [[ -n "${VORTEX_ALLOW_DEBUG_SIGN:-}" ]]; then
  gradle_args+=("-PvortexAllowDebugSign=${VORTEX_ALLOW_DEBUG_SIGN}")
fi
gradle "${gradle_args[@]}" :app:assembleRelease

src=app/build/outputs/apk/release/app-release.apk
if [[ ! -f "$src" ]]; then
  echo "Expected signed release APK at $src (check signing secrets or VORTEX_ALLOW_DEBUG_SIGN)." >&2
  exit 1
fi

tools="$ANDROID_HOME/build-tools/36.0.0"
"$tools/zipalign" -c 4 "$src"
"$tools/apksigner" verify "$src"
unzip -Z1 "$src" | grep -Fx "lib/$abi/libvortex_android.so"

mkdir -p build
out="build/VortexMC-android-${abi}-v${version}.apk"
cp "$src" "$out"
sha256sum "$out"
