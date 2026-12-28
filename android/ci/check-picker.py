"""Drive the actual launcher and DocumentsUI on a disposable CI emulator."""
import json
import os
from pathlib import Path
import re
import struct
import subprocess
import time
import xml.etree.ElementTree as ET

if os.environ.get("GITHUB_ACTIONS") != "true" or os.environ.get("ANDROID_SERIAL") != "emulator-5554":
    raise SystemExit("Requires a hosted clean Android emulator")
package = "space.vortexmc.android.dev"
root = "/sdcard/Documents/VortexCiLibrary"
screens = Path("build/screens")

def adb(*args):
    return subprocess.check_output(["adb", *args], timeout=20)

def shell(*args):
    return adb("shell", *args).decode().strip()

def tap(x, y):
    shell("input", "tap", str(x), str(y))
    time.sleep(1)

def capture(name):
    (screens / (name + ".png")).write_bytes(adb("exec-out", "screencap", "-p"))

def click(label, optional=False):
    for _ in range(3):
        shell("uiautomator", "dump", "/sdcard/library.xml")
        ui = ET.fromstring(adb("exec-out", "cat", "/sdcard/library.xml"))
        for node in ui.iter("node"):
            if node.get("text","").strip().casefold()!=label.casefold() or node.get("enabled")!="true":
                continue
            left,top,right,bottom = map(int,re.findall(r"\d+",node.get("bounds")))
            tap((left+right)//2,(top+bottom)//2)
            return
        if optional:
            return
        time.sleep(1)
    raise RuntimeError("DocumentsUI did not offer "+label)

center = struct.unpack(">I",(screens/"entry.png").read_bytes()[16:20])[0]//2

def create(index):
    # The rail starts at x=96 logical pixels. Rows are 60 logical pixels high.
    tap(205,410+index*51)
    capture("new-instance-"+str(index))
    tap(center,403)
    shell("input","text","VortexCi"+str(index))
    time.sleep(1)
    if "mInputShown=true" in shell("dumpsys","input_method"):
        shell("input","keyevent","BACK")
        time.sleep(1)
    tap(center+166,619)
    time.sleep(3)
    capture("saved-"+str(index))
    paths=shell("find",root+"/instances","-name","instance.json").splitlines()
    data=[json.loads(shell("cat",path)) for path in paths]
    if sorted(row["name"] for row in data)!=["VortexCi"+str(i) for i in range(index+1)]:
        raise RuntimeError("Unexpected saved instances after creating instance "+str(index))
    if len({row["id"] for row in data})!=len(data):
        raise RuntimeError("Reused instance id")

def run():
    if shell("getprop","ro.kernel.qemu")!="1":
        raise RuntimeError("Storage smoke test requires an emulator")
    shell("mkdir",root)
    tap(207,160)
    time.sleep(2)
    tap(757,880)
    time.sleep(2)
    capture("picker")
    click("VortexCiLibrary")
    click("Use this folder")
    click("Allow")
    time.sleep(4)
    create(0)
    shell("am","force-stop",package)
    shell("am","start","-W","-n",package+"/space.vortexmc.android.LauncherEntry")
    time.sleep(3)
    if os.environ.get("VORTEX_MINECRAFT_SIGN_IN","").lower()=="true":
        click("Continue without signing in")
    time.sleep(7)
    capture("reopened")
    # A second successful creation through the next sidebar row requires both
    # a persisted write grant and the original row to have been loaded again.
    create(1)
    tap(207,112)
    time.sleep(2)
    capture("instances-after-reopen")
    print("SAF picker persisted across process restart and both instance records verified.")

try:
    run()
except Exception:
    capture("picker-failure")
    raise
