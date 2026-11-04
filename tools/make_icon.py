"""Draws the VortexMC app icon (original artwork) and writes the .ico / .png files.

Run: python tools/make_icon.py        (needs Pillow; dev tool only, the app never imports it)
Outputs: vortexmc/ui/assets/vortexmc.ico (tray, Windows exe, installer), vortexmc.png (AppImage, Discord art asset upload).
"""
from __future__ import annotations

import math
from pathlib import Path

from PIL import Image, ImageDraw

OUT = Path(__file__).resolve().parent.parent / "vortexmc" / "ui" / "assets"
SIZE = 1024
ACCENT = (124, 140, 255)
BG_TOP, BG_BOTTOM = (30, 36, 64), (14, 16, 26)


def background() -> Image.Image:
    img = Image.new("RGBA", (SIZE, SIZE))
    px = img.load()
    for y in range(SIZE):
        t = y / (SIZE - 1)
        row = tuple(round(a + (b - a) * t) for a, b in zip(BG_TOP, BG_BOTTOM)) + (255,)
        for x in range(SIZE):
            px[x, y] = row
    mask = Image.new("L", (SIZE, SIZE), 0)
    ImageDraw.Draw(mask).rounded_rectangle((0, 0, SIZE - 1, SIZE - 1), radius=int(SIZE * 0.22), fill=255)
    img.putalpha(mask)
    return img


def arm(draw: ImageDraw.ImageDraw, phase: float, alpha: int) -> None:
    """One spiral arm: a polyline of discs that grows outward and thins toward the middle."""
    cx = cy = SIZE / 2
    steps = 260
    for i in range(steps):
        t = i / (steps - 1)                       # 0 centre .. 1 rim
        angle = phase + t * 2.7 * math.pi
        r = SIZE * (0.04 + 0.36 * t ** 0.85)
        x, y = cx + r * math.cos(angle), cy + r * math.sin(angle)
        w = SIZE * (0.012 + 0.05 * t)
        draw.ellipse((x - w, y - w, x + w, y + w), fill=ACCENT + (alpha,))


def main() -> None:
    OUT.mkdir(parents=True, exist_ok=True)
    img = background()
    layer = Image.new("RGBA", (SIZE, SIZE), (0, 0, 0, 0))
    d = ImageDraw.Draw(layer)
    for k, alpha in enumerate((255, 190, 120)):
        arm(d, k * 2 * math.pi / 3, alpha)
    img = Image.alpha_composite(img, layer)
    core = ImageDraw.Draw(img)
    r = SIZE * 0.045
    core.ellipse((SIZE / 2 - r, SIZE / 2 - r, SIZE / 2 + r, SIZE / 2 + r), fill=(240, 243, 255, 255))
    img.resize((256, 256), Image.LANCZOS).save(OUT / "vortexmc.png")
    img.save(OUT / "vortexmc.ico", sizes=[(s, s) for s in (16, 24, 32, 48, 64, 128, 256)])
    print("wrote", OUT / "vortexmc.ico", OUT / "vortexmc.png")


if __name__ == "__main__":
    main()
