#!/usr/bin/env python3
"""Capture the native 66-view review in isolated data homes on headless Weston."""
import argparse
import os
import json
import shutil
import zipfile
from pathlib import Path
import struct
import subprocess
import tempfile
import time

ROOT = Path(__file__).resolve().parents[1]
ROUTES = dict(
    home="Home@01-home-bookshelf", discover="Discover@09-discover",
    instances="Instances@17-instances-cards", servers="Servers@running+servers",
    horizon="Horizon@25-horizon", skins="Skin@20-skin-catalog+skins",
    accounts="Accounts@23-accounts-3-players", appearance="Settings@37-settings-appearance",
    trash="Trash", savedskins="Skin@21-skin-my-skins+savedskins",
    catalog="Skin@20-skin-catalog+catalog", capes="Skin@22-skin-capes+capes",
    serverconsole="Servers@detail+console", addons="Servers@detail+addons",
    serverprefs="Servers@detail+settings", join="Servers@detail+join",
    **{key: "Horizon@25-horizon+" + key for key in ["hbuilds", "hinstances", "hserver", "houtput"]},
    overview="Instance@26-northstar-overview", mods="Instance@27-northstar-mods",
    modinfo="Instance@54-northstar-mod-information", versions="Instance@27-northstar-mods+versions",
    packs="Instance@28-northstar-resource-packs", shaders="Instance@29-northstar-shaders",
    worlds="Instance@31-northstar-worlds", savedservers="Instance@33-northstar-servers",
    shots="Instance@32-northstar-screenshots", backups="Instance@34-northstar-backups",
    diagnostics="Instance@35-northstar-diagnostics", instanceprefs="Instance@36-northstar-settings",
    wallpapers="Settings@38-settings-wallpapers", presets="Settings@39-settings-presets",
    interface="Settings@40-settings-interface", taborder="Settings@51-settings-tab-order",
    startup="Settings@41-settings-home-startup", motion="Settings@42-settings-motion-sound",
    launcher="Settings@43-settings-launcher", java="Settings@44-settings-java",
    dlsettings="Settings@45-settings-downloads", storage="Settings@46-settings-storage",
    usage="Settings@53-settings-usage", security="Settings@47-settings-security-privacy",
    audit="Settings@52-settings-audit-log", updates="Settings@48-settings-updates",
    about="Settings@49-settings-about", jump="Home@01-home-bookshelf+jump",
    downloads="Downloads@05-downloads", notifications="Notifications@06-notifications",
    accountmenu="Account@account", refresh="Refresh@refresh", picker="Home@04-home-choose-instance",
    logs="Instance@26-northstar-overview+logs", newinstance="Instances@17-instances-cards+newinstance",
    transfer="Instance@31-northstar-worlds+transfer", review="Discover@09-discover+review",
    blocked="Home@01-home-bookshelf+blocked", addserver="Servers@running+addserver",
    createserver="Servers@running+createserver", addaccount="Accounts@23-accounts-3-players+addaccount",
    offline="Accounts@23-accounts-3-players+offline", ely="Accounts@23-accounts-3-players+ely",
    confirm="Instances@17-instances-cards+confirm", close="Home@01-home-bookshelf+close",
)
ROUTES["import"] = "Instances@17-instances-cards+import"
LIVE = dict(home="Home", instances="Instances", overview="instance=better-adventures-44e0a7/overview",
            mods="instance=better-adventures-44e0a7/content", worlds="instance=horizon-7f3a21/saves",
            trash="Trash", accounts="Accounts", settings="Settings")


def shot_name(route):
    key, _, state = route.lower().partition("@")
    name = state if state[:1].isdigit() else key + ("-" + state if state else "")
    return name.replace("/", "-").replace("=", "-")


def capture(args, wallpaper):
    with tempfile.TemporaryDirectory(prefix="vortex-review-") as tmp:
        base = Path(tmp)
        data = base / "data"
        output = base / "shots"
        env = dict(os.environ, HOME=tmp, XDG_RUNTIME_DIR=tmp, XDG_CACHE_HOME=str(base / "cache"),
                   XDG_CONFIG_HOME=str(base / "config"), XDG_DATA_HOME=str(base / "share"),
                   VORTEXMC_HOME=str(data), WAYLAND_DISPLAY="review-wl", WINIT_UNIX_BACKEND="wayland")
        for key in ["DISPLAY", "DBUS_SESSION_BUS_ADDRESS", "VORTEXMC_UI_MOTION_FRAMES"]:
            env.pop(key, None)
        subprocess.run([ROOT / "scripts/seed-fixture-home.sh", data], check=True, env=env)
        if args.extra_mods:
            mods = data / "instances/better-adventures-44e0a7/minecraft/mods"
            for index in range(args.extra_mods):
                with zipfile.ZipFile(mods / f"sample-{index}.jar", "w") as jar:
                    meta = dict(schemaVersion=1, id=f"sample{index}", version="1.0.0",
                                name=f"Sample mod {index}")
                    jar.writestr("fabric.mod.json", json.dumps(meta))
        states = LIVE if args.live else ROUTES
        chosen = args.views.split(",") if args.views else list(states)
        routes = [states[name] for name in chosen]
        weston = subprocess.Popen(
            ["weston", "--backend=headless-backend.so", "--shell=kiosk-shell.so", "--no-config",
             "--width=1920", "--height=1080", "--socket=review-wl", "--idle-time=0"], env=env)
        try:
            for _ in range(150):
                if (base / "review-wl").exists():
                    break
                if weston.poll() is not None:
                    raise RuntimeError("Weston could not start")
                time.sleep(0.02)
            env.update(VORTEXMC_UI_TOUR=",".join(routes), VORTEXMC_UI_TOUR_DIR=str(output),
                       VORTEXMC_UI_TOUR_MS=str(args.delay), VORTEXMC_UI_TOUR_SIZE="1920x1080",
                       VORTEXMC_UI_TOUR_WALLPAPER=wallpaper)
            dest = args.output / wallpaper
            dest.mkdir(parents=True, exist_ok=True)
            started = time.monotonic()
            remaining = set(chosen)
            peak = anon_peak = file_peak = 0
            with subprocess.Popen([args.binary.resolve()], env=env, cwd=tmp) as app:
                try:
                    while True:
                        running = app.poll() is None
                        try:
                            for line in Path(f"/proc/{app.pid}/status").read_text().splitlines():
                                if line.startswith("VmHWM:"):
                                    peak = max(peak, int(line.split()[1]))
                                elif line.startswith("RssAnon:"):
                                    anon_peak = max(anon_peak, int(line.split()[1]))
                                elif line.startswith("RssFile:"):
                                    file_peak = max(file_peak, int(line.split()[1]))
                        except (ProcessLookupError, FileNotFoundError):
                            pass
                        for name in sorted(remaining):
                            image = output / (shot_name(states[name]) + ".png")
                            if not image.exists() or image.stat().st_size < 36:
                                continue
                            with image.open("rb") as f:
                                header = f.read(24)
                                f.seek(-12, 2)
                                if f.read(8) != b"\0\0\0\0IEND":
                                    continue
                            if (header[:8] != b"\x89PNG\r\n\x1a\n" or
                                    struct.unpack(">II", header[16:]) != (1920, 1080)):
                                raise ValueError(f"{name} did not render at 1920x1080")
                            shutil.move(image, dest / (name + ".png"))
                            remaining.remove(name)
                            print(f"{wallpaper} {name} after {time.monotonic()-started:.1f}s", flush=True)
                        if not running:
                            break
                        if time.monotonic() - started > max(300, len(chosen) * 35):
                            raise TimeoutError("Review exceeded its time budget")
                        time.sleep(0.2)
                finally:
                    if app.poll() is None:
                        app.kill()
                print(f"{wallpaper} captured {len(chosen) - len(remaining)}/{len(chosen)}"
                      f", launcher peak RSS {peak / 1024:.1f} MiB"
                      f", sampled anonymous high {anon_peak / 1024:.1f} MiB"
                      f", sampled file-backed high {file_peak / 1024:.1f} MiB", flush=True)
                if app.returncode or remaining:
                    raise RuntimeError(f"Launcher exit {app.returncode}, missing {sorted(remaining)}")
        finally:
            weston.terminate()
            weston.wait(timeout=10)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=Path)
    parser.add_argument("output", type=Path)
    parser.add_argument("--views", help="Comma-separated subset of review names")
    parser.add_argument("--live", action="store_true", help="Open seeded data through live route hooks")
    parser.add_argument("--extra-mods", type=int, default=0,
                        help="Seed additional synthetic mod jars for --live measurements")
    parser.add_argument("--delay", type=int, default=1600)
    parser.add_argument("--wallpapers", default="lakeside,windmill-dusk")
    args = parser.parse_args()
    for wallpaper in args.wallpapers.split(","):
        capture(args, wallpaper)
