"""Discord Rich Presence over Discord's own local IPC.

Discord listens on a named pipe (Windows) or a Unix socket (Linux/macOS) on this machine, so nothing here touches
the network. Wire format (checked against community protocol notes, never run against a real Discord here):
every packet is an 8-byte header, two little-endian uint32 (opcode, JSON length), then the JSON.
Handshake = opcode 0 `{"v":1,"client_id":...}`, answered by a FRAME whose evt is READY; SET_ACTIVITY is a FRAME.
Replies are small, so anything larger than MAX_FRAME is treated as garbage and the connection is dropped.
"""
from __future__ import annotations

import json
import logging
import os
import socket
import struct
import sys
import time
import uuid
from pathlib import Path
from typing import Callable

log = logging.getLogger(__name__)

OP_HANDSHAKE, OP_FRAME, OP_CLOSE, OP_PING, OP_PONG = 0, 1, 2, 3, 4
MAX_FRAME = 64 * 1024
SLOTS = range(10)
TIMEOUT = 3.0


class DiscordUnavailable(Exception):
    """Discord is not running, or refused us. Normal: the caller retries later."""


class Conn:
    """What the protocol needs from a pipe or socket. Both implementations enforce a timeout."""

    def send(self, data: bytes) -> None: ...
    def recv(self, n: int, timeout: float) -> bytes: ...
    def close(self) -> None: ...


class _UnixConn(Conn):
    def __init__(self, path: str):
        self.sock = socket.socket(socket.AF_UNIX, socket.SOCK_STREAM)
        self.sock.settimeout(TIMEOUT)
        try:
            self.sock.connect(path)
        except OSError:
            self.sock.close()
            raise

    def send(self, data: bytes) -> None:
        self.sock.sendall(data)

    def recv(self, n: int, timeout: float) -> bytes:
        self.sock.settimeout(timeout)
        out = b""
        while len(out) < n:
            chunk = self.sock.recv(n - len(out))
            if not chunk:
                raise DiscordUnavailable("Discord closed the connection")
            out += chunk
        return out

    def close(self) -> None:
        try:
            self.sock.close()
        except OSError:
            pass


class _PipeConn(Conn):
    """Windows named pipe. Reads poll PeekNamedPipe so they can time out (a plain read would block forever)."""

    def __init__(self, path: str):
        self.f = open(path, "r+b", buffering=0)  # raises OSError when the pipe does not exist

    def send(self, data: bytes) -> None:
        self.f.write(data)

    def recv(self, n: int, timeout: float) -> bytes:
        import ctypes
        from ctypes import wintypes
        peek = ctypes.windll.kernel32.PeekNamedPipe  # type: ignore[attr-defined]
        import msvcrt
        handle = msvcrt.get_osfhandle(self.f.fileno())  # type: ignore[attr-defined]
        deadline, out = time.monotonic() + timeout, b""
        while len(out) < n:
            avail = wintypes.DWORD(0)
            if not peek(handle, None, 0, None, ctypes.byref(avail), None):
                raise DiscordUnavailable("Discord closed the connection")
            if avail.value:
                out += self.f.read(min(n - len(out), avail.value))
            elif time.monotonic() > deadline:
                raise TimeoutError("Discord did not answer")
            else:
                time.sleep(0.02)
        return out

    def close(self) -> None:
        try:
            self.f.close()
        except OSError:
            pass


def socket_dirs(environ=None) -> list[str]:
    """Where a Unix Discord puts its socket: the runtime dir first, then the Flatpak and Snap subfolders."""
    env = os.environ if environ is None else environ
    base = next((env[k] for k in ("XDG_RUNTIME_DIR", "TMPDIR", "TMP", "TEMP") if env.get(k)), "/tmp")
    return [base, f"{base}/app/com.discordapp.Discord", f"{base}/snap.discord", f"{base}/snap.discord-canary"]


def candidate_paths(platform: str | None = None, environ=None) -> list[str]:
    if (platform or sys.platform) == "win32":
        return [rf"\\?\pipe\discord-ipc-{i}" for i in SLOTS]
    return [str(Path(d) / f"discord-ipc-{i}") for d in socket_dirs(environ) for i in SLOTS]


def encode(op: int, payload: dict) -> bytes:
    body = json.dumps(payload, separators=(",", ":")).encode("utf-8")
    return struct.pack("<II", op, len(body)) + body


def read_frame(conn: Conn, timeout: float = TIMEOUT) -> tuple[int, dict]:
    op, length = struct.unpack("<II", conn.recv(8, timeout))
    if length > MAX_FRAME:
        raise DiscordUnavailable("Discord sent an oversized reply")
    try:
        data = json.loads(conn.recv(length, timeout).decode("utf-8")) if length else {}
    except ValueError as e:
        raise DiscordUnavailable("Discord sent an unreadable reply") from e
    return op, data if isinstance(data, dict) else {}


def _open_default(path: str) -> Conn:
    return _PipeConn(path) if sys.platform == "win32" else _UnixConn(path)


class DiscordIPC:
    """One connection. Not thread-safe: Presence drives it from a single worker thread."""

    def __init__(self, client_id: str, paths: list[str] | None = None, opener: Callable[[str], Conn] = _open_default):
        self.client_id = client_id
        self._paths = paths if paths is not None else candidate_paths()
        self._open = opener
        self._conn: Conn | None = None

    @property
    def connected(self) -> bool:
        return self._conn is not None

    def connect(self) -> None:
        """Try each slot until one answers the handshake with READY. Raises DiscordUnavailable."""
        last: Exception | None = None
        for path in self._paths:
            try:
                conn = self._open(path)
            except OSError as e:
                last = e
                continue
            try:
                conn.send(encode(OP_HANDSHAKE, {"v": 1, "client_id": self.client_id}))
                op, data = read_frame(conn)
            except (OSError, TimeoutError, DiscordUnavailable, struct.error) as e:
                conn.close()
                last = e
                continue
            if op == OP_FRAME and data.get("evt") == "READY":
                self._conn = conn
                return
            conn.close()
            last = DiscordUnavailable(str(data.get("message") or "Discord refused the connection"))
        raise DiscordUnavailable(str(last) if last else "Discord is not running")

    def set_activity(self, activity: dict | None) -> bool:
        """Show `activity`, or clear it with None. False when Discord answered with an error (not fatal)."""
        if self._conn is None:
            raise DiscordUnavailable("not connected")
        nonce = uuid.uuid4().hex
        args: dict = {"pid": os.getpid()}
        if activity is not None:
            args["activity"] = activity
        try:
            self._conn.send(encode(OP_FRAME, {"cmd": "SET_ACTIVITY", "args": args, "nonce": nonce}))
            while True:
                op, data = read_frame(self._conn)
                if op == OP_PING:
                    self._conn.send(encode(OP_PONG, data))
                elif op == OP_CLOSE:
                    raise DiscordUnavailable("Discord closed the connection")
                elif op == OP_FRAME and data.get("nonce") == nonce:
                    return data.get("evt") != "ERROR"
        except (OSError, TimeoutError, struct.error) as e:
            self.close()
            raise DiscordUnavailable(str(e) or "connection lost") from e
        except DiscordUnavailable:
            self.close()
            raise

    def close(self) -> None:
        conn, self._conn = self._conn, None
        if conn is None:
            return
        try:
            conn.send(encode(OP_CLOSE, {}))
        except (OSError, TimeoutError):
            pass
        conn.close()
