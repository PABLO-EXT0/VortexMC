"""What an image file really is, from its bytes. Nothing here decodes pixels: a hostile file gets no further than its header.

A name ending in .png proves nothing, so every screenshot is checked before it is listed, served or thumbnailed.
"""
from __future__ import annotations

import os
import struct
from dataclasses import dataclass
from pathlib import Path

MAX_BYTES = 128 * 1024 ** 2     # a 16-bit 4K PNG (Horizon's HDR copy) stays well under this
MAX_SIDE = 16384
MAX_PIXELS = 2 ** 27
HEAD = 64 * 1024                # JPEG size markers sit near the start; a file that hides them further is refused
PNG_MAGIC = b"\x89PNG\r\n\x1a\n"
PNG_END = b"\x00\x00\x00\x00IEND\xaeB`\x82"
JPEG_SOF = {0xC0, 0xC1, 0xC2, 0xC3, 0xC5, 0xC6, 0xC7, 0xC9, 0xCA, 0xCB, 0xCD, 0xCE, 0xCF}


@dataclass(frozen=True)
class ImageFacts:
    kind: str       # png | jpeg
    width: int
    height: int
    complete: bool  # its end marker is there; False while the game is still writing it


def _sane(width: int, height: int) -> bool:
    return 0 < width <= MAX_SIDE and 0 < height <= MAX_SIDE and width * height <= MAX_PIXELS


def _jpeg_size(data: bytes) -> tuple[int, int] | None:
    at = 2
    while at + 9 < len(data):
        if data[at] != 0xFF:
            return None
        marker = data[at + 1]
        if marker == 0xFF:      # fill byte
            at += 1
            continue
        if marker in JPEG_SOF:
            height, width = struct.unpack(">HH", data[at + 5:at + 9])
            return width, height
        if marker == 0xDA or marker == 0xD9:
            return None
        length = struct.unpack(">H", data[at + 2:at + 4])[0]
        if length < 2:
            return None
        at += 2 + length
    return None


def parse_head(head: bytes) -> tuple[str, int, int] | None:
    """(kind, width, height) from a file's first bytes, or None when they are neither a sane PNG nor a sane JPEG."""
    if head[:8] == PNG_MAGIC and head[12:16] == b"IHDR" and len(head) >= 24:
        width, height = struct.unpack(">II", head[16:24])
        return ("png", width, height) if _sane(width, height) else None
    if head[:3] == b"\xff\xd8\xff":
        size = _jpeg_size(head)
        return ("jpeg", *size) if size and _sane(*size) else None
    return None


def image_facts(path: Path, size: int | None = None) -> ImageFacts | None:
    """None for anything that is not a usable PNG or JPEG: wrong bytes, too large, absurd dimensions, unreadable."""
    try:
        size = os.path.getsize(path) if size is None else size
        if not 0 < size <= MAX_BYTES:
            return None
        with open(path, "rb") as f:
            found = parse_head(f.read(HEAD))
            if found is None:
                return None
            f.seek(max(0, size - len(PNG_END)))
            tail = f.read()
    except OSError:
        return None
    kind, width, height = found
    return ImageFacts(kind, width, height, tail.endswith(PNG_END) if kind == "png" else tail.rstrip(b"\x00").endswith(b"\xff\xd9"))


_PNG_KEEP = {b"IHDR", b"PLTE", b"tRNS", b"IDAT", b"IEND"}


def _strip_png(data: bytes) -> bytes:
    out, at = [PNG_MAGIC], len(PNG_MAGIC)
    while at + 12 <= len(data):
        length = struct.unpack(">I", data[at:at + 4])[0]
        end = at + 12 + length
        if end > len(data):
            raise ValueError("cut short")
        if data[at + 4:at + 8] in _PNG_KEEP:
            out.append(data[at:end])
        if data[at + 4:at + 8] == b"IEND":
            return b"".join(out)
        at = end
    raise ValueError("no end marker")


def _strip_jpeg(data: bytes) -> bytes:
    """Drops comment and APP1..15 segments (EXIF, XMP, ICC). The picture data after the scan header is copied as it is."""
    out, at = [data[:2]], 2
    while at + 4 <= len(data):
        if data[at] != 0xFF:
            raise ValueError("bad marker")
        marker = data[at + 1]
        if marker == 0xFF:
            at += 1
            continue
        if marker == 0xDA:      # start of scan: the rest is picture data
            out.append(data[at:])
            return b"".join(out)
        size = struct.unpack(">H", data[at + 2:at + 4])[0]
        if size < 2 or at + 2 + size > len(data):
            raise ValueError("cut short")
        if not (0xE1 <= marker <= 0xEF or marker == 0xFE):
            out.append(data[at:at + 2 + size])
        at += 2 + size
    raise ValueError("no picture data")


def strip_metadata(data: bytes) -> bytes | None:
    """The same picture without text, EXIF, XMP or colour profile chunks. No pixels are decoded. None if the bytes are not a
    whole PNG or JPEG."""
    found = parse_head(data[:HEAD])
    if found is None:
        return None
    try:
        return _strip_png(data) if found[0] == "png" else _strip_jpeg(data)
    except (ValueError, struct.error):
        return None
