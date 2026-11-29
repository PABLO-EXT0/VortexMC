"""Convert the webview UI's woff2 fonts to TrueType for the native UI (Slint loads TTF/OTF, not woff2).

    python3 tools/native_ui/build_fonts.py

Reads vortexmc/ui/assets/fonts/*.woff2, writes crates/vx-ui/assets/fonts/*.ttf (variable fonts keep their wght axis).
Needs fonttools and brotli. The output is committed; rerun only when the woff2 files change.
"""
import glob
import os

from fontTools.ttLib import TTFont

ROOT = os.path.join(os.path.dirname(__file__), "..", "..")
for src in sorted(glob.glob(os.path.join(ROOT, "vortexmc/ui/assets/fonts/*.woff2"))):
    font = TTFont(src)
    font.flavor = None
    out = os.path.join(ROOT, "crates/vx-ui/assets/fonts", os.path.basename(src)[:-6] + ".ttf")
    font.save(out)
    print(os.path.basename(out), os.path.getsize(out) // 1024, "KB")
