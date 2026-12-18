#!/bin/bash
# usage: scripts/seed-fixture-home.sh <dir>
# Writes a fake VortexMC data home (VORTEXMC_HOME) so live, non-tour routes render offline:
#   accounts.json            one offline account, "Pablo" (active)
#   instances/<id>/          six instances (Northstar = horizon-7f3a21, the id the tour uses)
#     instance.json          the fields the instance list and overview read
#     minecraft/saves/       worlds with level.dat (gzip NBT)
#     minecraft/screenshots/ bundled wallpapers, resized to 640x360 PNG (Pillow first; else ImageMagick `magick`/`convert`; else a plain .webp copy)
#     minecraft/servers.dat  server list (uncompressed NBT)
#   backups/<id>/            backup pairs (<stamp>.json + <stamp>.zip), one instance has a world, a full instance, and none
# The dir is replaced if it exists. Only the layout matters; the content is invented.
set -eu
if [ $# -lt 1 ] || [ -z "$1" ]; then echo "usage: $0 <dir>" >&2; exit 2; fi
dir=$1
command -v python3 >/dev/null || { echo "missing python3" >&2; exit 1; }
rm -rf "$dir"
mkdir -p "$dir"
python3 - "$dir" "$(cd "$(dirname "$0")/.." && pwd)/crates/vx-home/assets/wallpapers" <<'PY'
import gzip, json, os, shutil, struct, subprocess, sys, time, zipfile, zlib

root = sys.argv[1]
wallpapers = sys.argv[2]
now = time.time()
DAY = 86400

def w(path, data, mode="w"):
    os.makedirs(os.path.dirname(path), exist_ok=True)
    with open(path, mode) as f:
        f.write(data)

# --- NBT (big-endian, named root compound) -------------------------------------------------
def nbt_str(s):
    b = s.encode("utf-8")
    return struct.pack(">H", len(b)) + b

def nbt_payload(tag, value):
    if tag == 1:
        return struct.pack(">b", value)
    if tag == 3:
        return struct.pack(">i", value)
    if tag == 4:
        return struct.pack(">q", value)
    if tag == 8:
        return nbt_str(value)
    if tag == 9:
        elem, items = value
        return struct.pack(">bi", elem, len(items)) + b"".join(nbt_payload(elem, i) for i in items)
    if tag == 10:
        out = b""
        for name, (t, v) in value.items():
            out += struct.pack(">b", t) + nbt_str(name) + nbt_payload(t, v)
        return out + b"\x00"
    raise ValueError(tag)

def nbt_root(compound):
    return b"\x0a" + nbt_str("") + nbt_payload(10, compound)

# --- screenshots: bundled wallpapers stand in for real pictures (covers are the newest shot) ---
def shot(path, key):
    src = os.path.join(wallpapers, key + ".webp")
    os.makedirs(os.path.dirname(path), exist_ok=True)
    try:
        from PIL import Image
    except ImportError:
        Image = None
    if Image is not None:
        Image.open(src).convert("RGB").resize((640, 360), Image.LANCZOS).save(path, "PNG")
    elif shutil.which("magick"):
        subprocess.run(["magick", src, "-resize", "640x360!", "-strip", path], check=True)
    elif os.name != "nt" and shutil.which("convert"):
        subprocess.run(["convert", src, "-resize", "640x360!", "-strip", path], check=True)
    else:
        # no resizer: keep the wallpaper bytes as they are, under a .webp name
        shutil.copyfile(src, os.path.splitext(path)[0] + ".webp")

# --- accounts -------------------------------------------------------------------------------
PABLO = "pablo-5c1e02"
w(os.path.join(root, "accounts.json"), json.dumps({
    "accounts": [{"id": PABLO, "type": "offline", "name": "Pablo",
                  "uuid": "6a1f3c0e2b7d4e9a8c51d0f3e7b2a946"}],
    "active": PABLO,
}, indent=2))

# --- instances ------------------------------------------------------------------------------
instances = [
    dict(id="horizon-7f3a21", name="Northstar", type="horizon", loader="horizon", mc="1.21.4",
         played=84 * 3600 + 12 * 60, ago=12 * 60, memory=6144, horizon_channel="nightly",
         worlds=[("Northstar Base", 1.21, "1.21.4"), ("Frost Ridge", 6, "1.21.4")],
         shots=["aurora", "cherry-grove", "lakeside"],
         servers=[("Vortex SMP", "play.vortex.example"), ("Build Lounge", "lounge.vortex.example")],
         backups=[("world", "Northstar Base", "Before the nether roof", 3 * DAY),
                  ("instance", None, "Full instance, pre-update", 9 * DAY)]),
    dict(id="cherry-grove-2b9d14", name="Cherry Grove", type="vanilla", loader="vanilla", mc="1.21.5",
         played=32 * 3600 + 8 * 60, ago=DAY, memory=4096,
         worlds=[("Cherry Grove", 3, "1.21.5")], shots=["cherry-dusk"],
         servers=[], backups=[("world", "Cherry Grove", "Spawn village", 6 * DAY)]),
    dict(id="better-adventures-44e0a7", name="Better Adventures", type="modded", loader="fabric", mc="1.21.1",
         played=18 * 3600 + 24 * 60, ago=3 * DAY, memory=6144,
         worlds=[("Adventure Map", 2, "1.21.1")], shots=["tropical-cove"],
         servers=[("Friends", "friends.vortex.example")], backups=[]),
    dict(id="sky-factory-91c3f8", name="Sky Factory", type="modded", loader="forge", mc="1.20.1",
         played=9 * 3600 + 3 * 60, ago=5 * DAY, memory=4096,
         worlds=[("Sky Start", 4, "1.20.1")], shots=["windmill-dusk"], servers=[], backups=[]),
    dict(id="winterhold-07ad5b", name="Winterhold", type="modded", loader="quilt", mc="1.20.1",
         played=6 * 3600 + 42 * 60, ago=7 * DAY, memory=4096,
         worlds=[("Winterhold", 5, "1.20.1")], shots=["aurora"], servers=[], backups=[]),
    dict(id="create-workshop-e6b218", name="Create Workshop", type="modded", loader="neoforge", mc="1.21.1",
         played=2 * 3600 + 11 * 60, ago=14 * DAY, memory=6144,
         worlds=[("Workshop", 8, "1.21.1")], shots=["lakeside"], servers=[], backups=[]),
]

def stamp(ts):
    return time.strftime("%Y%m%d-%H%M%S", time.gmtime(ts))

for inst in instances:
    base = os.path.join(root, "instances", inst["id"])
    game = os.path.join(base, "minecraft")
    last = now - inst["ago"]
    data = {
        "id": inst["id"], "name": inst["name"], "type": inst["type"],
        "mc_version": inst["mc"], "created": now - 60 * DAY, "last_played": last,
        "playtime_s": inst["played"], "sessions": 12, "longest_session_s": 7200,
        "memory_mb": inst["memory"], "width": 0, "height": 0, "java_path": "", "jvm_args": "",
        "loader": inst["loader"], "loader_version": "",
    }
    if inst["type"] == "horizon":
        data["horizon_build"] = ""
        data["horizon_channel"] = inst["horizon_channel"]
        data["horizon_auto_update"] = False
    w(os.path.join(base, "instance.json"), json.dumps(data, indent=2))
    os.makedirs(game, exist_ok=True)

    for i, (world, days, version) in enumerate(inst["worlds"]):
        wdir = os.path.join(game, "saves", world)
        played = now - days * DAY
        level = {"Data": (10, {
            "LevelName": (8, world),
            "LastPlayed": (4, int(played * 1000)),
            "Version": (10, {"Name": (8, version), "Id": (3, 0), "Snapshot": (1, 0)}),
            "GameType": (3, 0), "Difficulty": (1, 2), "allowCommands": (1, 0),
        })}
        w(os.path.join(wdir, "level.dat"), gzip.compress(nbt_root(level)), "wb")

    for i, key in enumerate(inst["shots"]):
        shot_time = now - (i + 1) * 2 * DAY
        name = time.strftime("%Y-%m-%d_%H.%M.%S", time.gmtime(shot_time)) + ".png"
        shot(os.path.join(game, "screenshots", name), key)

    if inst["servers"]:
        entries = [(10, {"name": (8, n), "ip": (8, ip), "hidden": (1, 0)}) for n, ip in inst["servers"]]
        servers = {"servers": (9, (10, [e[1] for e in entries]))}
        w(os.path.join(game, "servers.dat"), nbt_root(servers), "wb")

    for kind, world, label, age in inst["backups"]:
        ts = now - age
        bid = stamp(ts) + "-" + ("a7k2" if kind == "world" else "q9d4")
        bdir = os.path.join(root, "backups", inst["id"])
        os.makedirs(bdir, exist_ok=True)
        meta = {"kind": kind, "label": label, "world": world or "", "created": ts,
                "files": 42 if kind == "instance" else 9, "mc_version": inst["mc"]}
        w(os.path.join(bdir, bid + ".json"), json.dumps(meta, indent=2))
        with zipfile.ZipFile(os.path.join(bdir, bid + ".zip"), "w", zipfile.ZIP_DEFLATED) as z:
            if kind == "world":
                z.writestr(f"saves/{world}/level.dat", b"fixture")
            else:
                z.writestr("instance.json", json.dumps({"id": inst["id"]}))
                z.writestr("minecraft/options.txt", "fov:0.0\n")
PY
echo "seeded fixture home: $dir"
