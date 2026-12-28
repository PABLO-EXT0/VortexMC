#!/usr/bin/env bash
# Runs only on a hosted GitHub Linux runner, against a new x86_64 AVD.
set -euo pipefail
[[ "${GITHUB_ACTIONS:-}" == true && "${ABI:-}" == x86_64 ]] || exit 2
cd "$(dirname "$0")/.."
export PATH="$ANDROID_HOME/cmdline-tools/latest/bin:$ANDROID_HOME/emulator:$ANDROID_HOME/platform-tools:$PATH"
image='system-images;android-36;google_apis;x86_64'
sdkmanager 'emulator' 'platform-tools' "$image"
export ANDROID_USER_HOME="$RUNNER_TEMP/vortex-android"
export ANDROID_AVD_HOME="$ANDROID_USER_HOME/avd"
mkdir -p "$ANDROID_AVD_HOME"
echo no | avdmanager create avd --name vortex-ci --package "$image" --force
emulator -list-avds | grep -Fx vortex-ci || { avdmanager list avd; exit 1; }
export ANDROID_SERIAL=emulator-5554
adb start-server
emulator -avd vortex-ci -port 5554 -memory 4096 -cores 2 -no-window -no-boot-anim -noaudio -no-snapshot -gpu swiftshader_indirect -accel on >"$RUNNER_TEMP/avd.log" 2>&1 &
emu=$!
cleanup() {
    timeout 8s adb logcat -d -s VortexJavaGame:V VortexWindowCheck:V AndroidRuntime:E | tail -90 || true
    timeout 5s adb emu kill >/dev/null 2>&1 || kill "$emu" || true
}
trap cleanup EXIT
for i in {1..120}; do
    if ! kill -0 "$emu"; then tail -45 "$RUNNER_TEMP/avd.log"; exit 1; fi
    if [[ "$(timeout 4s adb shell getprop sys.boot_completed 2>/dev/null | tr -d '\r')" == 1 ]]; then break; fi
    sleep 3
done
[[ "$(timeout 4s adb shell getprop sys.boot_completed | tr -d '\r')" == 1 ]]
adb shell wm size 922x2048
adb shell wm density 320
adb shell settings put system accelerometer_rotation 0
adb shell settings put system user_rotation 1
adb shell input keyevent 82
# Exercise the exported entry and the existing signed-out button on a clean AVD.
apk=app/build/outputs/apk/debug/app-debug.apk
package=space.vortexmc.android.dev
adb install -r "$apk"
adb shell am start -W -n "$package/space.vortexmc.android.LauncherEntry"
sleep 3
timeout 15s adb shell uiautomator dump /sdcard/launcher.xml >/dev/null
adb exec-out cat /sdcard/launcher.xml > "$RUNNER_TEMP/launcher.xml"
python3 - "$RUNNER_TEMP/launcher.xml" <<'PYTHON'
import re, subprocess, sys, xml.etree.ElementTree as ET
for item in ET.parse(sys.argv[1]).iter('node'):
    if item.get('text', '').lower() == 'continue without signing in':
        x1, y1, x2, y2 = map(int, re.findall(r'\d+', item.attrib['bounds']))
        subprocess.run(['adb', 'shell', 'input', 'tap', str((x1+x2)//2), str((y1+y2)//2)], check=True)
        break
PYTHON
sleep 7
mkdir -p build/screens
adb exec-out screencap -p > build/screens/entry.png
if adb shell dumpsys activity activities | grep 'mResumedActivity\|topResumedActivity' | grep 'VortexActivity'; then
    for page in home:160 instances:112 discover:252 player:300; do
        adb shell input tap 207 "${page#*:}"
        sleep 3
        adb exec-out screencap -p > "build/screens/${page%:*}.png"
    done
fi
adb shell am force-stop "$package"
gradle --no-daemon --max-workers=2 -PvortexAbi=x86_64 :app:connectedDebugAndroidTest
