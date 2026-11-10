"""Traces the swirl in tools/icon_source.png into vortexmc/ui/assets/mark.svg, a one-colour shape the UI paints with the accent.

Run: python tools/trace_mark.py       (needs opencv-python and numpy; dev tool only)
The arms are found by their colour (orange against the dark tile), their outlines smoothed and written on a 32 x 32 grid.
"""
from __future__ import annotations

from pathlib import Path

import cv2
import numpy as np

HERE = Path(__file__).resolve().parent
OUT = HERE.parent / "vortexmc" / "ui" / "assets" / "mark.svg"


def main() -> None:
    img = cv2.imread(str(HERE / "icon_source.png"))
    b, g, r = (img[..., i].astype(int) for i in range(3))
    mask = ((r - b > 90) & (r > 150)).astype(np.uint8) * 255      # the glowing orange, not the dark tile or its halo
    mask = cv2.morphologyEx(mask, cv2.MORPH_OPEN, np.ones((3, 3), np.uint8))
    mask = cv2.GaussianBlur(mask, (0, 0), 2.2)
    contours, _ = cv2.findContours((mask > 127).astype(np.uint8), cv2.RETR_EXTERNAL, cv2.CHAIN_APPROX_NONE)
    contours = [c for c in contours if cv2.contourArea(c) > 400]
    ys, xs = np.concatenate([c[:, 0, 1] for c in contours]), np.concatenate([c[:, 0, 0] for c in contours])
    x0, x1, y0, y1 = xs.min(), xs.max(), ys.min(), ys.max()
    scale = 28.0 / max(x1 - x0, y1 - y0)                          # 2px of air on every side of the 32 box
    ox, oy = 16 - (x0 + x1) / 2 * scale, 16 - (y0 + y1) / 2 * scale
    parts = []
    for c in contours:
        c = cv2.approxPolyDP(c, 1.2, True)[:, 0, :]
        pts = [(x * scale + ox, y * scale + oy) for x, y in c]
        parts.append("M" + "L".join(f"{x:.2f} {y:.2f}" for x, y in pts) + "Z")
    OUT.write_text(f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 32 32"><path d="{"".join(parts)}"/></svg>\n', encoding="utf-8")
    print("wrote", OUT, len(contours), "arms")


if __name__ == "__main__":
    main()
