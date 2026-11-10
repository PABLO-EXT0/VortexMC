"""Builds the VortexMC app icon files from tools/icon_source.png (the orange swirl) and writes the .ico / .png files.

Run: python tools/make_icon.py        (needs Pillow; dev tool only, the app never imports it)
Outputs: vortexmc/ui/assets/vortexmc.ico (tray, Windows exe, installer), vortexmc.png (AppImage, Discord art asset upload).
The in-app mark (vortexmc/ui/assets/mark.svg, the same swirl as a one-colour shape) comes from tools/trace_mark.py.
"""
from __future__ import annotations

from pathlib import Path

from PIL import Image, ImageDraw

HERE = Path(__file__).resolve().parent
OUT = HERE.parent / "vortexmc" / "ui" / "assets"
SOURCE = HERE / "icon_source.png"
SIZE = 1024


def rounded(img: Image.Image) -> Image.Image:
    """The square artwork with the same rounded corners every app icon gets."""
    img = img.convert("RGBA").resize((SIZE, SIZE), Image.LANCZOS)
    mask = Image.new("L", (SIZE * 2, SIZE * 2), 0)
    ImageDraw.Draw(mask).rounded_rectangle((0, 0, SIZE * 2 - 1, SIZE * 2 - 1), radius=int(SIZE * 2 * 0.22), fill=255)
    img.putalpha(mask.resize((SIZE, SIZE), Image.LANCZOS))
    return img


def main() -> None:
    OUT.mkdir(parents=True, exist_ok=True)
    img = rounded(Image.open(SOURCE))
    img.resize((256, 256), Image.LANCZOS).save(OUT / "vortexmc.png")
    img.save(OUT / "vortexmc.ico", sizes=[(s, s) for s in (16, 24, 32, 48, 64, 128, 256)])
    print("wrote", OUT / "vortexmc.ico", OUT / "vortexmc.png")


if __name__ == "__main__":
    main()
