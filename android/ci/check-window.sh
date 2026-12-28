#!/usr/bin/env bash
# Runs only on a hosted GitHub Linux runner, against a new x86_64 AVD.
set -euo pipefail
[[ "${GITHUB_ACTIONS:-}" == true && "${ABI:-}" == x86_64 ]] || exit 2
cd "$(dirname "$0")/.."
export PATH="$ANDROID_HOME/cmdline-tools/latest/bin:$ANDROID_HOME/emulator:$ANDROID_HOME/platform-tools:$PATH"
image='system-images;android-36;google_apis;x86_64'
sdkmanager 'emulator' 'platform-tools' "$image"
echo no | avdmanager create avd --name vortex-ci --package "$image" --force
export ANDROID_SERIAL=emulator-5554
emulator -avd vortex-ci -port 5554 -memory 4096 -cores 2 -no-window -no-boot-anim -noaudio -no-snapshot -gpu swiftshader_indirect -accel on >"$RUNNER_TEMP/avd.log" 2>&1 &
emu=$!
cleanup() {
    adb logcat -d -s VortexJavaGame:V VortexWindowCheck:V AndroidRuntime:E | tail -90 || true
    adb emu kill >/dev/null 2>&1 || kill "$emu" || true
}
trap cleanup EXIT
for i in {1..120}; do
    if ! kill -0 "$emu"; then tail -45 "$RUNNER_TEMP/avd.log"; exit 1; fi
    if [[ "$(adb shell getprop sys.boot_completed 2>/dev/null | tr -d '\r')" == 1 ]]; then break; fi
    sleep 3
done
[[ "$(adb shell getprop sys.boot_completed | tr -d '\r')" == 1 ]]
adb shell wm size 922x2048
adb shell wm density 320
adb shell settings put system accelerometer_rotation 0
adb shell settings put system user_rotation 1
adb shell input keyevent 82
gradle --no-daemon --max-workers=2 -PvortexAbi=x86_64 :app:connectedDebugAndroidTest
