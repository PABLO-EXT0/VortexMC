#!/usr/bin/env python3
"""Writes the Home tiles' background pictures (crates/vx-ui/assets/home/*.jpg) from the mockups' voxel scenes.
The app crops, scrims and rounds them at each tile's size (src/home_art.rs). Needs Pillow."""
import os, sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(HERE, "mockups"))
import art  # noqa: E402

OUT = os.path.join(HERE, "..", "..", "crates", "vx-ui", "assets", "home")
# the scene of each loader (hero), plus the news tile's
SCENES = {"vanilla": "vanilla", "fabric": "survival", "quilt": "skyblock", "forge": "create", "neoforge": "atm",
          "horizon": "horizon", "news": "hardcore"}

os.makedirs(OUT, exist_ok=True)
for name, kind in SCENES.items():
    art.scene(kind, 960, 540, art.SEEDS[kind], 0.62).save(os.path.join(OUT, name + ".jpg"), quality=82, optimize=True)
print("written to", os.path.relpath(OUT))
