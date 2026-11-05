"""Server List Ping: ask a Minecraft server (1.7 or newer) who is online, and answer with plain, bounded data.

Only runs when the player asks (a pack can ship a servers.dat, and opening a page must not contact its hosts). The
reply is untrusted: sizes are capped, the message of the day is flattened to text, and the icon is checked to be a PNG.
"""
from __future__ import annotations

import base64
import ipaddress
import json
import re
import socket
import struct
import time
from concurrent.futures import ThreadPoolExecutor

from ..core.errors import ValidationError

DEFAULT_PORT = 25565
TIMEOUT = 3.0
MAX_REPLY = 1024 * 1024
MAX_FAVICON = 48 * 1024
MAX_SERVERS = 64
_HOST = re.compile(r"^[^\s/\\:@?#\[\]<>\x00-\x1f]{1,253}\Z")
_CODES = re.compile("§.")


def parse_address(text: object) -> tuple[str, int]:
    """'host', 'host:port', '[v6]' or '[v6]:port' -> (host, port). Raises ValidationError with a plain reason."""
    value = text.strip() if isinstance(text, str) else ""
    if not value or len(value) > 260:
        raise ValidationError("Type the server address, like play.example.com or 192.168.1.20:25566")
    host, port = value, DEFAULT_PORT
    if value.startswith("["):
        end = value.find("]")
        if end < 0:
            raise ValidationError("That address is missing a closing bracket")
        host, rest = value[1:end], value[end + 1:]
        try:
            ipaddress.IPv6Address(host)
        except ValueError as e:
            raise ValidationError("That is not a valid IPv6 address") from e
        if rest and not rest.startswith(":"):
            raise ValidationError("Only a port can follow the address")
        value = rest[1:] if rest else ""
    elif value.count(":") == 1:
        host, value = value.split(":")
    elif value.count(":") > 1:
        raise ValidationError("Put an IPv6 address in square brackets, like [::1]:25565")
    else:
        value = ""
    if value:
        if not value.isdigit() or not 1 <= int(value) <= 65535:
            raise ValidationError("The port must be a number from 1 to 65535")
        port = int(value)
    if not _HOST.match(host) and not host.count(":"):
        raise ValidationError("That address has characters a server name cannot have")
    return host, port


def _varint(n: int) -> bytes:
    n &= 0xFFFFFFFF
    out = bytearray()
    while True:
        part, n = n & 0x7F, n >> 7
        out.append(part | (0x80 if n else 0))
        if not n:
            return bytes(out)


def _read_exact(sock: socket.socket, n: int) -> bytes:
    buf = bytearray()
    while len(buf) < n:
        chunk = sock.recv(min(65536, n - len(buf)))
        if not chunk:
            raise ConnectionError("closed")
        buf += chunk
    return bytes(buf)


def _read_varint(sock: socket.socket) -> int:
    value = 0
    for shift in range(0, 35, 7):
        b = _read_exact(sock, 1)[0]
        value |= (b & 0x7F) << shift
        if not b & 0x80:
            return value
    raise ValueError("bad varint")


def _packet(pid: int, body: bytes = b"") -> bytes:
    data = _varint(pid) + body
    return _varint(len(data)) + data


def flatten(node: object, budget: list[int], depth: int = 0) -> str:
    """A chat component (text, list, or object with extra) as plain text, within a character budget."""
    if budget[0] <= 0 or depth > 8:
        return ""
    if isinstance(node, str):
        text = _CODES.sub("", node)
    elif isinstance(node, list):
        text = "".join(flatten(n, budget, depth + 1) for n in node)
    elif isinstance(node, dict):
        text = flatten(node.get("text", ""), budget, depth + 1) + flatten(node.get("extra", []), budget, depth + 1)
    else:
        return ""
    text = "".join(c for c in text if c == "\n" or c.isprintable())[:budget[0]]
    budget[0] -= len(text)
    return text


def _favicon(value: object) -> str:
    prefix = "data:image/png;base64,"
    if not isinstance(value, str) or not value.startswith(prefix) or len(value) > MAX_FAVICON * 2:
        return ""
    try:
        raw = base64.b64decode(value[len(prefix):], validate=True)
    except ValueError:
        return ""
    return value if len(raw) <= MAX_FAVICON and raw.startswith(b"\x89PNG\r\n\x1a\n") else ""


def _int(value: object, lo: int = 0, hi: int = 10_000_000) -> int | None:
    return value if isinstance(value, int) and not isinstance(value, bool) and lo <= value <= hi else None


def _clean(reply: object, latency: int | None) -> dict:
    if not isinstance(reply, dict):
        raise ValueError("not an object")
    version = reply.get("version") if isinstance(reply.get("version"), dict) else {}
    players = reply.get("players") if isinstance(reply.get("players"), dict) else {}
    return {"ok": True, "error": "", "latency_ms": latency, "motd": flatten(reply.get("description"), [200]).strip(),
            "version": flatten(str(version.get("name", "")), [40]), "online": _int(players.get("online")),
            "max": _int(players.get("max")), "favicon": _favicon(reply.get("favicon"))}


def _fail(message: str) -> dict:
    return {"ok": False, "error": message, "latency_ms": None, "motd": "", "version": "", "online": None, "max": None, "favicon": ""}


def ping(address: str, timeout: float = TIMEOUT) -> dict:
    """Never raises: a failure is {'ok': False, 'error': 'plain reason'}."""
    try:
        host, port = parse_address(address)
    except ValidationError as e:
        return _fail(e.message)
    try:
        with socket.create_connection((host, port), timeout=timeout) as sock:
            sock.settimeout(timeout)
            hello = _varint(-1) + _varint(len(host.encode())) + host.encode() + struct.pack(">H", port) + _varint(1)
            sock.sendall(_packet(0, hello) + _packet(0))
            length = _read_varint(sock)
            if not 2 <= length <= MAX_REPLY:
                return _fail("It did not answer like a Minecraft server (1.7 or newer).")
            body = _read_exact(sock, length)
            if body[0] != 0:
                return _fail("It did not answer like a Minecraft server (1.7 or newer).")
            size, used = 0, 1
            for shift in range(0, 35, 7):
                b = body[used]
                used += 1
                size |= (b & 0x7F) << shift
                if not b & 0x80:
                    break
            reply = json.loads(body[used:used + size].decode("utf-8", errors="replace"))
            latency = None
            try:
                started = time.monotonic()
                sock.sendall(_packet(1, struct.pack(">q", 1)))
                _read_exact(sock, _read_varint(sock))
                latency = max(1, round((time.monotonic() - started) * 1000))
            except (OSError, ValueError):
                pass
            return _clean(reply, latency)
    except socket.gaierror:
        return _fail("Could not find that address.")
    except (socket.timeout, TimeoutError):
        return _fail(f"No answer within {int(timeout)} seconds.")
    except ConnectionRefusedError:
        return _fail("The server refused the connection. It may be offline.")
    except (OSError, ValueError, IndexError, UnicodeError):
        return _fail("It did not answer like a Minecraft server (1.7 or newer).")


def ping_many(addresses: list[str]) -> list[dict]:
    with ThreadPoolExecutor(max_workers=8, thread_name_prefix="ping") as pool:
        return list(pool.map(ping, addresses[:MAX_SERVERS]))
