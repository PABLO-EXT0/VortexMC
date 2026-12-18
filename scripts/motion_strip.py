"""Composes motion frames into strips and GIFs.

Input: a directory of <shot>-t<ms>.png frames (scripts/local-shots.sh with VORTEXMC_UI_MOTION_FRAMES).
Output, per shot: <shot>-strip.png (the frames side by side, labelled with their ms) and <shot>.gif.

usage: python3 -I scripts/motion_strip.py [--lib DIR] <frames-dir>
"""

import argparse
import os
import re
import sys

FRAME = re.compile(r"^(?P<shot>.+)-t(?P<ms>\d{3})\.png$")
STRIP_WIDTH = 480  # each frame in the strip
GIF_WIDTH = 960  # each frame in the GIF
HOLD_MS = 400  # the last GIF frame stays this long
BACKGROUND = (16, 16, 20)
LABEL = (235, 235, 240)


def group_frames(directory):
    """shot -> [(ms, path)] sorted by ms."""
    shots = {}
    for name in sorted(os.listdir(directory)):
        match = FRAME.match(name)
        if match:
            shots.setdefault(match["shot"], []).append(
                (int(match["ms"]), os.path.join(directory, name))
            )
    for frames in shots.values():
        frames.sort()
    return shots


def scaled(image, width):
    height = round(image.height * width / image.width)
    return image.resize((width, height), Image.LANCZOS)


def compose_strip(frames, out_path, font):
    images = [scaled(Image.open(path).convert("RGB"), STRIP_WIDTH) for _, path in frames]
    gap = 12
    top = 34
    width = len(images) * STRIP_WIDTH + (len(images) + 1) * gap
    height = top + max(i.height for i in images) + gap
    canvas = Image.new("RGB", (width, height), BACKGROUND)
    draw = ImageDraw.Draw(canvas)
    for index, ((ms, _), image) in enumerate(zip(frames, images)):
        x = gap + index * (STRIP_WIDTH + gap)
        draw.text((x + 4, 8), f"+{ms} ms", fill=LABEL, font=font)
        canvas.paste(image, (x, top))
    canvas.save(out_path, optimize=True)


def compose_gif(frames, out_path):
    images = [
        scaled(Image.open(path).convert("RGB"), GIF_WIDTH).convert(
            "P", palette=Image.Palette.ADAPTIVE
        )
        for _, path in frames
    ]
    durations = []
    for index, (ms, _) in enumerate(frames):
        if index + 1 < len(frames):
            durations.append(max(20, frames[index + 1][0] - ms))
        else:
            durations.append(HOLD_MS)
    images[0].save(
        out_path,
        save_all=True,
        append_images=images[1:],
        duration=durations,
        loop=0,
        disposal=2,
    )


def main(argv):
    parser = argparse.ArgumentParser()
    parser.add_argument("--lib", help="extra site directory holding Pillow (pip --target)")
    parser.add_argument("directory")
    args = parser.parse_args(argv)
    if args.lib:
        sys.path.insert(0, args.lib)
    global Image, ImageDraw, ImageFont
    from PIL import Image, ImageDraw, ImageFont

    try:
        font = ImageFont.load_default(size=20)
    except TypeError:
        font = ImageFont.load_default()

    shots = group_frames(args.directory)
    if not shots:
        print(f"no <shot>-tNNN.png frames in {args.directory}", file=sys.stderr)
        return 1
    for shot, frames in sorted(shots.items()):
        compose_strip(frames, os.path.join(args.directory, f"{shot}-strip.png"), font)
        compose_gif(frames, os.path.join(args.directory, f"{shot}.gif"))
        print(f"{shot}: {len(frames)} frames -> {shot}-strip.png, {shot}.gif")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
