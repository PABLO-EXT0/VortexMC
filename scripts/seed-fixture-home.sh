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
#   icon-bearing mods/packs  under instances/better-adventures-44e0a7/minecraft (Content and Packs pages)
#   trash/<id>/              general trash, trashed 1-4 days ago: an instance, a hosted server and a mod
#     meta.json              kind, label, rel, is_dir, size, trashed_at (unix seconds), instance_id
#     item                   the trashed instance folder, server folder, or mod jar
#   trash/worlds/<id>/       world trash: two worlds (one from Northstar, one from an instance that no longer exists)
#     meta.json              instance_id, instance_name, world_name, folder, rel, size, deleted_at, purge_at, reason, state
#     world/level.dat        the trashed world folder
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
         shots=["aurora", "windmill-dusk", "lakeside"],
         servers=[("Vortex SMP", "play.vortex.example"), ("Build Lounge", "lounge.vortex.example")],
         backups=[("world", "Northstar Base", "Before the nether roof", 3 * DAY),
                  ("instance", None, "Full instance, pre-update", 9 * DAY)]),
    dict(id="cherry-grove-2b9d14", name="Cherry Grove", type="vanilla", loader="vanilla", mc="1.21.5",
         played=32 * 3600 + 8 * 60, ago=DAY, memory=4096,
         worlds=[("Cherry Grove", 3, "1.21.5")], shots=["windmill-dusk"],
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

# --- icon-bearing mods and packs: the live Content and Packs pages must show their pictures ---
# Better Adventures (Fabric) gets mods whose icons use each candidate rule (a Fabric size map, a NeoForge
# logoFile with a leading slash, a Quilt string, a mod with no picture), and packs with pack.png, a shader logo,
# a folder pack, and one of each with no picture. Pictures are plain 64 px PNGs written without Pillow.
def png_image(rgb, size=64):
    def chunk(kind, data):
        return struct.pack(">I", len(data)) + kind + data + struct.pack(">I", zlib.crc32(kind + data) & 0xFFFFFFFF)
    raw = b"".join(b"\x00" + bytes(rgb) * size for _ in range(size))
    return (b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", size, size, 8, 2, 0, 0, 0))
            + chunk(b"IDAT", zlib.compress(raw)) + chunk(b"IEND", b""))

def zip_at(path, members):
    os.makedirs(os.path.dirname(path), exist_ok=True)
    with zipfile.ZipFile(path, "w", zipfile.ZIP_DEFLATED) as z:
        for name, data in members:
            z.writestr(name, data)

BLUE, AMBER, GREEN, ROSE = (59, 130, 246), (245, 158, 11), (16, 185, 129), (244, 63, 94)
ba = os.path.join(root, "instances", "better-adventures-44e0a7", "minecraft")
def fabric_json(mid, name, icon=None):
    meta = {"schemaVersion": 1, "id": mid, "version": "1.0.0", "name": name, "environment": "*"}
    if icon is not None:
        meta["icon"] = icon
    return json.dumps(meta)
zip_at(os.path.join(ba, "mods", "tiny-feed-1.0.jar"), [
    ("fabric.mod.json", fabric_json("tinyfeed", "Tiny Feed", {"16": "assets/tinyfeed/icon-16.png", "128": "./assets/tinyfeed/icon.png"})),
    ("assets/tinyfeed/icon-16.png", png_image(BLUE, 16)),
    ("assets/tinyfeed/icon.png", png_image(BLUE)),
])
zip_at(os.path.join(ba, "mods", "slate-works-2.3.jar"), [
    ("META-INF/neoforge.mods.toml", 'modLoader="javafml"\nloaderVersion="[1,)"\nlogoFile="/logo.png"\n\n[[mods]]\nmodId="slateworks"\nversion="2.3"\ndisplayName="Slate Works"\n'),
    ("logo.png", png_image(AMBER)),
])
zip_at(os.path.join(ba, "mods", "quilt-glow-0.9.jar"), [
    ("quilt.mod.json", json.dumps({"schema_version": 1, "quilt_loader": {"id": "quiltglow", "version": "0.9", "metadata": {"name": "Quilt Glow", "icon": "quilt.png"}}})),
    ("quilt.png", png_image(GREEN)),
])
zip_at(os.path.join(ba, "mods", "plain-0.1.jar"), [("fabric.mod.json", fabric_json("plainmod", "Plain Mod"))])

zip_at(os.path.join(ba, "resourcepacks", "Soft Leaves.zip"), [
    ("pack.mcmeta", json.dumps({"pack": {"pack_format": 34, "description": "Soft leaves"}})),
    ("pack.png", png_image(GREEN)),
])
folder_pack = os.path.join(ba, "resourcepacks", "Clear Water")
w(os.path.join(folder_pack, "pack.mcmeta"), json.dumps({"pack": {"pack_format": 34, "description": "Clear water"}}))
w(os.path.join(folder_pack, "pack.png"), png_image(BLUE), "wb")
zip_at(os.path.join(ba, "resourcepacks", "Autumn Birch.zip"), [
    ("pack.mcmeta", json.dumps({"pack": {"pack_format": 34, "description": "No picture"}})),
])
zip_at(os.path.join(ba, "shaderpacks", "Warm Light.zip"), [
    ("shaders/logo.png", png_image(AMBER)),
    ("shaders/composite.fsh", "void main() {}"),
])
zip_at(os.path.join(ba, "shaderpacks", "Evening Mist.zip"), [
    ("pack.png", png_image(ROSE)),
    ("shaders/composite.fsh", "void main() {}"),
])
zip_at(os.path.join(ba, "shaderpacks", "Alpine Sky.zip"), [
    ("shaders/composite.fsh", "void main() {}"),
])
# --- trash: items trashed 1-4 days ago, so the Trash page has rows to show -----------------------
# General trash (trash/<id>/) needs meta.json with id == folder name, an `item`, and a rel. The restore code only
# accepts rels under instances/ (RESTORE_BASES), so the "Friends SMP" server row, whose rel is servers/..., shows in
# the list but restore refuses it.
# World trash (trash/worlds/<id>/) needs meta.json and a `world` folder; its id is 12 lowercase hex digits.
def tree_bytes(path):
    if os.path.isdir(path):
        return sum(os.path.getsize(os.path.join(d, f)) for d, _, names in os.walk(path) for f in names)
    return os.path.getsize(path)

TRASH = os.path.join(root, "trash")

def trash_entry(tid, days_ago, kind, label, rel, instance_id, is_dir):
    home = os.path.join(TRASH, tid)
    meta = {"id": tid, "kind": kind, "label": label, "rel": rel, "is_dir": is_dir,
            "size": tree_bytes(os.path.join(home, "item")), "trashed_at": now - days_ago * DAY,
            "instance_id": instance_id}
    w(os.path.join(home, "meta.json"), json.dumps(meta, indent=2))

# general: an instance that was deleted
OLD_SURVIVAL = "old-survival-4a8e21"
w(os.path.join(TRASH, "q7m2x9kp4r1d", "item", "instance.json"), json.dumps({
    "id": OLD_SURVIVAL, "name": "Old Survival", "type": "vanilla", "mc_version": "1.20.4",
    "created": now - 400 * DAY, "last_played": now - 30 * DAY, "playtime_s": 40 * 3600, "sessions": 9,
    "longest_session_s": 5400, "memory_mb": 4096, "width": 0, "height": 0, "java_path": "", "jvm_args": "",
    "loader": "vanilla", "loader_version": "",
}, indent=2))
trash_entry("q7m2x9kp4r1d", 3.5, "instance", "Old Survival", "instances/" + OLD_SURVIVAL, "", True)

# general: a hosted server folder with a valid server.json (validate::id, ServerManifest::from_json)
w(os.path.join(TRASH, "h8t3v6ns2c0e", "item", "server.json"), json.dumps({
    "format": 1, "name": "Friends SMP", "kind": "paper", "mc_version": "1.21.4", "build": "129",
    "port": 25565, "ram_mb": 4096, "offline": False, "created": now - 90 * DAY, "java_major": 21,
}, indent=2))
trash_entry("h8t3v6ns2c0e", 1.5, "server", "Friends SMP", "servers/friends-smp", "", True)

# general: a mod jar taken out of Northstar (a small fabric jar, so the file is a real zip)
zip_at(os.path.join(TRASH, "z4b1k7wf9m3j", "item"), [("fabric.mod.json", fabric_json("sodium", "Sodium"))])
trash_entry("z4b1k7wf9m3j", 2, "mod", "sodium-0.5.8.jar", "instances/horizon-7f3a21/minecraft/mods/sodium-0.5.8.jar",
            "horizon-7f3a21", False)

# world trash: a level.dat for a trashed world, same NBT layout as the saves above
def trashed_world(wid, days_ago, instance_id, instance_name, world, version, dv, folder):
    home = os.path.join(TRASH, "worlds", wid)
    level = {"Data": (10, {
        "LevelName": (8, world), "DataVersion": (3, dv),
        "LastPlayed": (4, int((now - days_ago * DAY) * 1000)),
        "Version": (10, {"Name": (8, version), "Id": (3, dv), "Snapshot": (1, 0)}),
        "GameType": (3, 0), "Difficulty": (1, 2), "allowCommands": (1, 0),
    })}
    w(os.path.join(home, "world", "level.dat"), gzip.compress(nbt_root(level)), "wb")
    deleted = now - days_ago * DAY
    meta = {"id": wid, "instance_id": instance_id, "instance_name": instance_name, "world_name": world,
            "folder": folder, "rel": f"instances/{instance_id}/minecraft/saves/{folder}",
            "size": tree_bytes(os.path.join(home, "world")), "data_version": dv, "version": version,
            "deleted_at": deleted, "purge_at": deleted + 7 * DAY, "reason": "delete", "state": "ready",
            "notified_soon": False}
    w(os.path.join(home, "meta.json"), json.dumps(meta, indent=2))

# a world from Northstar (exists) and one from an instance that was deleted (does not exist)
trashed_world("3e9a07c5d2b1", 2.5, "horizon-7f3a21", "Northstar", "Skyblock", "1.21.4", 4189, "Skyblock")
trashed_world("c01f8e4a6d97", 4, "retired-lab-9f2d6c", "Retired Lab", "Creative Test", "1.20.1", 3465, "Creative Test")
PY
echo "seeded fixture home: $dir"
