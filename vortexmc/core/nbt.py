"""A small NBT reader and writer for level.dat and servers.dat.

Both files can be edited by hand, by mods or by a modpack, so they are untrusted: the size, nesting depth and every
length are checked before anything is allocated, and a bad file is a ValidationError, never a crash.
Integers keep their NBT type through a read and a write (Byte, Short, Long subclasses; a plain int is an Int).
"""
from __future__ import annotations

import struct
import zlib
from typing import Any

from .errors import ValidationError

MAX_BYTES = 16 * 1024 * 1024   # decompressed
MAX_DEPTH = 24


class Byte(int):
    pass


class Short(int):
    pass


class Long(int):
    pass


class Float(float):
    pass


class ByteArray(bytes):
    pass


class IntArray(list):
    pass


class LongArray(list):
    pass


class NbtList(list):
    def __init__(self, items=(), elem: int = 10):
        super().__init__(items)
        self.elem = elem


def _bad(why: str = "") -> ValidationError:
    return ValidationError(f"That file is not valid NBT data{': ' + why if why else ''}")


class _Reader:
    def __init__(self, data: bytes):
        self.d, self.i = data, 0

    def take(self, n: int) -> bytes:
        if n < 0 or self.i + n > len(self.d):
            raise _bad("it ends early")
        out = self.d[self.i:self.i + n]
        self.i += n
        return out

    def num(self, fmt: str):
        return struct.unpack(fmt, self.take(struct.calcsize(fmt)))[0]

    def text(self) -> str:
        return self.take(self.num(">H")).decode("utf-8", errors="replace")

    def count(self, unit: int) -> int:
        n = self.num(">i")
        if n < 0 or n * unit > len(self.d) - self.i:
            raise _bad("a length is wrong")
        return n

    def tag(self, kind: int, depth: int) -> Any:
        if depth > MAX_DEPTH:
            raise _bad("it nests too deeply")
        if kind == 1:
            return Byte(self.num(">b"))
        if kind == 2:
            return Short(self.num(">h"))
        if kind == 3:
            return self.num(">i")
        if kind == 4:
            return Long(self.num(">q"))
        if kind == 5:
            return Float(self.num(">f"))
        if kind == 6:
            return self.num(">d")
        if kind == 7:
            return ByteArray(self.take(self.count(1)))
        if kind == 8:
            return self.text()
        if kind == 9:
            elem = self.num(">b")
            if not 0 <= elem <= 12:
                raise _bad("a list has an unknown type")
            n = self.count(1)
            if n and elem == 0:
                raise _bad("a list has no type")
            return NbtList([self.tag(elem, depth + 1) for _ in range(n)], elem or 10)
        if kind == 10:
            out: dict[str, Any] = {}
            while True:
                t = self.num(">b")
                if t == 0:
                    return out
                if not 1 <= t <= 12:
                    raise _bad("a tag has an unknown type")
                key = self.text()   # the name comes first in the file, so read it first
                out[key] = self.tag(t, depth + 1)
        if kind == 11:
            return IntArray(self.num(">i") for _ in range(self.count(4)))
        if kind == 12:
            return LongArray(self.num(">q") for _ in range(self.count(8)))
        raise _bad("a tag has an unknown type")


def unpack(data: bytes) -> bytes:
    """The raw NBT bytes, gunzipped when the file is compressed (and never larger than MAX_BYTES)."""
    if data[:2] != b"\x1f\x8b":
        if len(data) > MAX_BYTES:
            raise _bad("it is too large")
        return data
    try:
        inflater = zlib.decompressobj(wbits=31)
        out = inflater.decompress(data, MAX_BYTES)
        if inflater.unconsumed_tail:
            raise _bad("it is too large")
        return out
    except zlib.error as e:
        raise _bad("it is damaged") from e


def loads(data: bytes) -> tuple[str, dict]:
    """(root name, root compound)."""
    r = _Reader(unpack(data))
    if r.num(">b") != 10:
        raise _bad("it does not start with a compound")
    name = r.text()
    return name, r.tag(10, 0)


def _kind(v: Any) -> int:
    for cls, k in ((bool, 1), (Byte, 1), (Short, 2), (Long, 4), (Float, 5), (int, 3), (float, 6), (ByteArray, 7), (bytes, 7),
                   (str, 8), (NbtList, 9), (IntArray, 11), (LongArray, 12), (dict, 10), (list, 9)):
        if isinstance(v, cls):
            return k
    raise ValidationError(f"Cannot store a {type(v).__name__} as NBT")


def _text(s: str) -> bytes:
    raw = s.encode("utf-8")
    if len(raw) > 0xFFFF:
        raise ValidationError("A text value is too long to store")
    return struct.pack(">H", len(raw)) + raw


def _payload(v: Any, kind: int) -> bytes:
    try:
        if kind == 1:
            return struct.pack(">b", int(v))
        if kind == 2:
            return struct.pack(">h", v)
        if kind == 3:
            return struct.pack(">i", v)
        if kind == 4:
            return struct.pack(">q", v)
        if kind == 5:
            return struct.pack(">f", v)
        if kind == 6:
            return struct.pack(">d", v)
        if kind == 7:
            return struct.pack(">i", len(v)) + bytes(v)
        if kind == 8:
            return _text(v)
        if kind == 9:
            elem = v.elem if isinstance(v, NbtList) else (_kind(v[0]) if v else 10)
            return struct.pack(">bi", elem if v else 0, len(v)) + b"".join(_payload(x, elem) for x in v)
        if kind == 10:
            return b"".join(struct.pack(">b", _kind(x)) + _text(k) + _payload(x, _kind(x)) for k, x in v.items()) + b"\x00"
        if kind == 11:
            return struct.pack(">i", len(v)) + b"".join(struct.pack(">i", x) for x in v)
        return struct.pack(">i", len(v)) + b"".join(struct.pack(">q", x) for x in v)
    except struct.error as e:
        raise ValidationError(f"A number does not fit its NBT type: {e}") from e


def dumps(name: str, root: dict) -> bytes:
    """Uncompressed bytes, the format servers.dat uses."""
    return struct.pack(">b", 10) + _text(name) + _payload(root, 10)
