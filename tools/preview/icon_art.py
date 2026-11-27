#!/usr/bin/env python3
"""Writes the VortexMC layout's instance icon tiles (crates/vx-ui/assets/blocks/*.png) from the mockups' voxel art.
The app scales them to the size shown (src/icons.rs). Needs Pillow."""
import os, sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(HERE, "mockups"))
import art  # noqa: E402

OUT = os.path.join(HERE, "..", "..", "crates", "vx-ui", "assets", "blocks")

os.makedirs(OUT, exist_ok=True)
pics = art.load_art()
for key in art.KEYS:
    art.icon_tile(pics, key, 160, 34).save(os.path.join(OUT, key + ".png"), optimize=True)
print("written to", os.path.relpath(OUT))
