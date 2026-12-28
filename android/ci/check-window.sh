#!/usr/bin/env bash
# Runs only on a hosted GitHub Linux runner, against a new x86_64 AVD.
set -euo pipefail
[[ "${GITHUB_ACTIONS:-}" == true && "${ABI:-}" == x86_64 ]] || exit 2
cd "$(dirname "$0")/.."
export PATH="$ANDROID_HOME/cmdline-tools/latest/bin:$ANDROID_HOME/emulator:$ANDROID_HOME/platform-tools:$PATH"
image='system-images;android-36;google_apis;x86_64'
sdkmanager 'emulator' 'platform-tools' "$image"
# Preserve the debug keystore used when the target APK was built.
export ANDROID_USER_HOME="$RUNNER_TEMP/vortex-android"
export ANDROID_AVD_HOME="$ANDROID_USER_HOME/avd"
mkdir -p "$ANDROID_AVD_HOME"
echo no | avdmanager create avd --name vortex-ci --package "$image" --force
emulator -list-avds | grep -Fx vortex-ci || { avdmanager list avd; exit 1; }
export ANDROID_SERIAL=emulator-5554
adb start-server
emulator -avd vortex-ci -skin 922x2048 -port 5554 -memory 4096 -cores 2 -no-window -no-boot-anim -noaudio -no-snapshot -gpu swiftshader_indirect -accel on >"$RUNNER_TEMP/avd.log" 2>&1 &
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
adb shell settings put secure immersive_mode_confirmations confirmed
adb shell wm size 922x2048
adb shell wm density 280
adb shell settings put system accelerometer_rotation 0
adb shell settings put system user_rotation 1
adb shell input keyevent 82
adb shell wm dismiss-keyguard
sleep 5
# Exercise the exported entry and the existing signed-out button on a clean AVD.
apk=app/build/outputs/apk/debug/app-debug.apk
package=space.vortexmc.android.dev
adb install -r "$apk"
adb shell am start -W -n "$package/space.vortexmc.android.LauncherEntry"
mkdir -p build/screens
sleep 4
adb exec-out screencap -p > build/screens/startup.png
# First boot can foreground System UI during rotation. Only use the existing
# signed-out control and check the foreground activity before another tap.
for attempt in 1 2 3 4; do
    if adb shell dumpsys activity activities | grep -E 'mResumedActivity|topResumedActivity' | grep VortexActivity; then break; fi
    if timeout 15s adb shell uiautomator dump /sdcard/launcher.xml >/dev/null; then
        adb exec-out cat /sdcard/launcher.xml > "$RUNNER_TEMP/launcher.xml"
        python3 - "$RUNNER_TEMP/launcher.xml" <<'PYTHON'
import re, subprocess, sys, xml.etree.ElementTree as ET
for item in ET.parse(sys.argv[1]).iter('node'):
    if item.get('package') != 'space.vortexmc.android.dev':
        continue
    if item.get('class')=='android.widget.Button':
        print('Launcher button',item.get('resource-id'),item.get('bounds'))
    if item.get('text', '').strip().casefold() == 'continue without signing in' and item.get('enabled')=='true':
        x1, y1, x2, y2 = map(int, re.findall(r'\d+', item.attrib['bounds']))
        subprocess.run(['adb', 'shell', 'input', 'tap', str((x1+x2)//2), str((y1+y2)//2)], check=True)
        break
PYTHON
    fi
    sleep 4
done
sleep 7
# The first-run immersive hint can still appear on Google APIs images.
if timeout 12s adb shell uiautomator dump /sdcard/immersive.xml >/dev/null; then
    adb exec-out cat /sdcard/immersive.xml > "$RUNNER_TEMP/immersive.xml"
    python3 - "$RUNNER_TEMP/immersive.xml" <<'PYTHON'
import sys, re, subprocess, xml.etree.ElementTree as ET
for n in ET.parse(sys.argv[1]).iter('node'):
    if n.get('text','').lower()=='got it' and n.get('package')=='com.android.systemui':
        x,y,r,b = map(int,re.findall(r'\d+',n.get('bounds')))
        subprocess.run(['adb','shell','input','tap',str((x+r)//2),str((y+b)//2)],check=True)
        break
PYTHON
fi
sleep 1
mkdir -p build/screens
adb exec-out screencap -p > build/screens/entry.png
picker_status=0
if adb shell dumpsys activity activities | grep 'mResumedActivity\|topResumedActivity' | grep 'VortexActivity'; then
    for page in home:160 instances:112 discover:252 player:300 horizon:347; do
        adb shell input tap 207 "${page#*:}"
        sleep 3
        adb exec-out screencap -p > "build/screens/${page%:*}.png"
        if [[ "${page%:*}" == discover ]]; then
            adb shell input tap 657 151
            sleep 1
            adb shell input tap 680 200
            sleep 5
            adb exec-out screencap -p > build/screens/curseforge.png
        fi
        if [[ "${page%:*}" == player ]]; then
            for section in catalog:112 capes:175; do
                adb shell input tap 1796 "${section#*:}"
                sleep 1
                adb exec-out screencap -p > "build/screens/player-${section%:*}.png"
            done
            adb shell input tap 1600 480
            sleep 1
            adb exec-out screencap -p > build/screens/player-signed-out.png
        fi
    done
    timeout 150s python3 ci/check-picker.py || picker_status=$?
    if [[ "$picker_status" == 0 ]]; then
        # Inspect the public metadata picker only. Do not select a skin or change an account.
        adb shell input tap 207 300
        sleep 2
        adb shell input tap 1796 112
        sleep 1
        adb shell input tap 1600 480
        sleep 8
        adb exec-out screencap -p > build/screens/player-catalog-rows.png
    fi
elif [[ "${VORTEX_ALLOW_SIGNED_OUT_TESTING:-false}" == true ]]; then
    echo "Launcher entry failed to reach VortexActivity."
    picker_status=1
else
    echo "Signed-out launcher disabled. Skipping storage and page navigation."
fi
adb shell am force-stop "$package"
# Exercise exactly the APK uploaded above. Do not rebuild or replace it under another certificate.
env -u ANDROID_USER_HOME gradle --no-daemon --max-workers=2 -PvortexAbi=x86_64 :app:assembleDebugAndroidTest
adb install -r app/build/outputs/apk/androidTest/debug/app-debug-androidTest.apk
adb shell am instrument -w -r "$package.test/androidx.test.runner.AndroidJUnitRunner" | tee "$RUNNER_TEMP/window-test.txt"
grep -Eq 'OK \(1 test\)' "$RUNNER_TEMP/window-test.txt"
exit "$picker_status"
