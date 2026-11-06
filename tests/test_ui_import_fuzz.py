"""P9 security re-run: hostile theme, preset and picture files. Each one is refused with a readable ValidationError or
comes back as plain values: never a crash, never a URL, CSS text or markup that the UI could paint."""
import base64
import json
import random
import struct
import zlib

import pytest

from vortexmc.core.errors import ValidationError
from vortexmc.services import appearance as svc
from vortexmc.services.home_media import save_skin_file

HOSTILE = [
    "url(https://evil.test/x.png)", "red;}body{background:url(//evil.test)", "</style><script>alert(1)</script>",
    "javascript:alert(1)", "expression(alert(1))", "#fff\n;", "var(--x)", chr(0x202E) + "evil", "a" * 5000, "", " ", None,
    True, 1e309, -1, 2 ** 64, [], {}, {"__proto__": {"x": 1}}, "#ggg", "#12345", "#1234567",
]
KEYS = ["theme", "accent", "colors", "density", "radius", "font", "glass_intensity", "tint_hue", "tint_strength",
        "surface_style", "constructor", "__proto__", "bg_image", "url", "css"]
PAINTABLE = ("url(", "://", "<", ">", ";", "{", "}", "expression", "javascript:", "var(")


def strings(value):
    if isinstance(value, str):
        yield value
    elif isinstance(value, dict):
        for k, v in value.items():
            yield str(k)
            yield from strings(v)
    elif isinstance(value, list):
        for v in value:
            yield from strings(v)


def assert_clean(values):
    """Names are shown as text (textContent), so only their length and control characters matter."""
    values = dict(values)
    name = values.pop("name", "")
    assert len(name) <= 60 and not any(ord(c) < 32 or 0x202A <= ord(c) <= 0x202E for c in name), name
    for s in strings(values):
        assert not any(p in s.lower() for p in PAINTABLE), s


def theme_text(rng):
    body = {"format": "vortexmc-theme", "version": rng.choice([1, 2, 3, "2", True, 0]), "name": rng.choice(HOSTILE[:9] + ["Mine"]),
            "theme": rng.choice(["dark", "light", *HOSTILE]), "accent": rng.choice(["#e8a33d", *HOSTILE])}
    for _ in range(rng.randint(0, 4)):
        key = rng.choice(KEYS)
        body[key] = rng.choice(HOSTILE + [{"surface": rng.choice(HOSTILE)}, {"bg": "#000000"}, 12])
    return json.dumps(body, allow_nan=True)


@pytest.mark.parametrize("seed", range(400))
def test_hostile_theme_files_are_refused_or_clean(seed):
    rng = random.Random(seed)
    try:
        patch = svc.parse_theme(theme_text(rng))
    except ValidationError as e:
        assert str(e) and len(str(e)) < 400
        return
    assert_clean(patch)


@pytest.mark.parametrize("seed", range(200))
def test_hostile_preset_files_are_refused_or_clean(seed):
    rng = random.Random(1000 + seed)
    values = {rng.choice(KEYS + ["hero", "sound", "theme_id", "bg_image"]): rng.choice(HOSTILE) for _ in range(rng.randint(0, 5))}
    text = json.dumps({"format": "vortexmc-preset", "version": 1, "name": rng.choice(HOSTILE[:9] + ["Mine"]), "values": values})
    try:
        record = svc.parse_preset(text)
    except ValidationError:
        return
    assert "bg_image" not in record["values"] and "theme_id" not in record["values"]
    assert_clean(record)


@pytest.mark.parametrize("text", ["", "[]", "null", "{", '{"format": "vortexmc-theme"}', "x" * (256 * 1024 + 1),
                                  json.dumps({"format": "vortexmc-theme", "version": 2, "theme": "dark", "accent": "#e8a33d", "a": {"b": [[[[]]]]}})])
def test_broken_theme_files_give_a_readable_error(text):
    with pytest.raises(ValidationError):
        svc.parse_theme(text)


def png(width, height, extra=b""):
    def chunk(kind, data):
        return struct.pack(">I", len(data)) + kind + data + struct.pack(">I", zlib.crc32(kind + data) & 0xFFFFFFFF)
    raw = b"".join(b"\x00" + b"\x00\x00\x00\x00" * width for _ in range(height))
    return (b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", width, height, 8, 6, 0, 0, 0)) + extra
            + chunk(b"IDAT", zlib.compress(raw)) + chunk(b"IEND", b""))


@pytest.mark.parametrize("kind,data", [
    ("skin", b"GIF89a" + b"\x00" * 64), ("skin", b"\xff\xd8\xff\xe0" + b"\x00" * 64), ("skin", png(128, 128)),
    ("skin", png(64, 65)), ("cape", png(64, 64)), ("flat", png(4096, 8)), ("skin", b"\x89PNG\r\n\x1a\n"),
    ("skin", b"\x89PNG\r\n\x1a\n" + b"\x00" * 40), ("skin", b"x" * (1024 ** 2 + 1)), ("nope", png(64, 64)),
])
def test_bad_pictures_are_refused(tmp_path, kind, data):
    with pytest.raises(ValidationError):
        save_skin_file(tmp_path, kind, base64.b64encode(data).decode())
    assert not any(tmp_path.iterdir())


@pytest.mark.parametrize("encoded", [None, 12, ["x"], "%%%not base64%%%", "data:image/png;base64,AAAA"])
def test_pictures_that_are_not_base64_text_are_refused(tmp_path, encoded):
    with pytest.raises(ValidationError):
        save_skin_file(tmp_path, "skin", encoded)


def test_a_good_skin_is_stored_under_a_name_of_our_own(tmp_path):
    name = save_skin_file(tmp_path, "skin", base64.b64encode(png(64, 64, extra=b"")).decode())
    assert "/" not in name and "\\" not in name and (tmp_path / name).is_file()
