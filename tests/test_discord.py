"""Discord IPC protocol (against a fake Discord on a Unix socket) and the presence rules (against a fake client)."""
import json
import socket
import struct
import sys
import threading

import pytest

from vortexmc.core.events import EventBus
from vortexmc.services.discord_ipc import (MAX_FRAME, OP_CLOSE, OP_FRAME, OP_HANDSHAKE, OP_PING, DiscordIPC,
                                           DiscordUnavailable, candidate_paths, encode)
from vortexmc.services.presence import CHECK, Presence, build_activity, clean

pytestmark = pytest.mark.skipif(sys.platform == "win32", reason="the fake Discord uses a Unix socket")
CID = "123456789012345678"


class FakeDiscord:
    """Accepts one client. `script` decides how it answers each frame."""

    def __init__(self, path, ready=True, reply_error=False, oversize=False, ping_first=False):
        self.path, self.received = str(path), []
        self.opts = dict(ready=ready, reply_error=reply_error, oversize=oversize, ping_first=ping_first)
        self.srv = socket.socket(socket.AF_UNIX)
        self.srv.bind(self.path)
        self.srv.listen(1)
        threading.Thread(target=self._serve, daemon=True).start()

    def _read(self, c):
        head = b""
        while len(head) < 8:
            chunk = c.recv(8 - len(head))
            if not chunk:
                return None
            head += chunk
        op, n = struct.unpack("<II", head)
        body = b""
        while len(body) < n:
            body += c.recv(n - len(body))
        return op, json.loads(body or b"{}")

    def _serve(self):
        c, _ = self.srv.accept()
        while (frame := self._read(c)) is not None:
            op, data = frame
            self.received.append((op, data))
            if op == OP_HANDSHAKE:
                c.sendall(encode(OP_FRAME, {"cmd": "DISPATCH", "evt": "READY" if self.opts["ready"] else "ERROR"}))
            elif data.get("cmd") == "SET_ACTIVITY":
                if self.opts["ping_first"]:
                    c.sendall(encode(OP_PING, {"n": 1}))
                if self.opts["oversize"]:
                    c.sendall(struct.pack("<II", OP_FRAME, MAX_FRAME + 1))
                    continue
                c.sendall(encode(OP_FRAME, {"cmd": "SET_ACTIVITY", "nonce": data["nonce"],
                                            "evt": "ERROR" if self.opts["reply_error"] else None}))
            elif op == OP_CLOSE:
                break
        c.close()


@pytest.fixture
def fake(tmp_path):
    made = []

    def make(**opts):
        d = FakeDiscord(tmp_path / f"discord-ipc-{len(made)}", **opts)
        made.append(d)
        return d
    return make


def test_handshake_set_and_clear_activity(fake):
    d = fake()
    ipc = DiscordIPC(CID, paths=[str(d.path) + "x", d.path])      # the first slot does not exist: skipped
    ipc.connect()
    assert ipc.connected
    assert ipc.set_activity({"details": "Playing Minecraft"}) is True
    assert ipc.set_activity(None) is True
    ipc.close()
    ops = [(op, data.get("cmd"), "activity" in data.get("args", {})) for op, data in d.received[:3]]
    assert d.received[0] == (OP_HANDSHAKE, {"v": 1, "client_id": CID})
    assert ops[1] == (OP_FRAME, "SET_ACTIVITY", True) and ops[2] == (OP_FRAME, "SET_ACTIVITY", False)


def test_error_reply_is_not_fatal_and_pings_are_answered(fake):
    d = fake(reply_error=True, ping_first=True)
    ipc = DiscordIPC(CID, paths=[d.path])
    ipc.connect()
    assert ipc.set_activity({"details": "x"}) is False
    assert ipc.connected


def test_no_discord_running(tmp_path):
    with pytest.raises(DiscordUnavailable):
        DiscordIPC(CID, paths=[str(tmp_path / "nope")]).connect()


def test_refused_handshake_and_oversize_reply(fake):
    with pytest.raises(DiscordUnavailable):
        DiscordIPC(CID, paths=[fake(ready=False).path]).connect()
    ipc = DiscordIPC(CID, paths=[fake(oversize=True).path])
    ipc.connect()
    with pytest.raises(DiscordUnavailable):
        ipc.set_activity({"details": "x"})
    assert not ipc.connected


def test_candidate_paths_per_platform():
    assert candidate_paths("win32")[0] == r"\\?\pipe\discord-ipc-0" and len(candidate_paths("win32")) == 10
    paths = candidate_paths("linux", {"XDG_RUNTIME_DIR": "/run/user/1000"})
    assert paths[0] == "/run/user/1000/discord-ipc-0"
    assert any("app/com.discordapp.Discord" in p for p in paths) and any("snap.discord" in p for p in paths)
    assert candidate_paths("linux", {})[0] == "/tmp/discord-ipc-0"


def test_clean_and_activity_never_leak_more_than_chosen():
    assert clean("  My\x00 \n world\u202e ") == "My world"
    assert clean("a") == "" and len(clean("x" * 500)) == 128
    inst = {"name": "Secret base", "mc_version": "1.21.4", "loader": "fabric", "type": "vanilla"}
    low = build_activity("minimal", inst, 100.7)
    assert low["details"] == "Playing Minecraft" and "state" not in low and "Secret" not in json.dumps(low)
    full = build_activity("full", inst, 100.7)
    assert full["details"] == "Playing Secret base" and full["state"] == "Fabric · Minecraft 1.21.4"
    assert full["timestamps"] == {"start": 100}
    horizon = build_activity("full", {"name": "H", "mc_version": "26.3", "type": "horizon"}, 1)
    assert horizon["details"] == "Playing Minecraft" and horizon["state"] == "Horizon · Minecraft 26.3"


class FakeIPC:
    log = []
    fail = False

    def __init__(self, cid):
        self.cid, self.connected = cid, False

    def connect(self):
        if FakeIPC.fail:
            raise DiscordUnavailable("not running")
        self.connected = True

    def set_activity(self, a):
        if FakeIPC.fail:
            raise DiscordUnavailable("connection lost")
        FakeIPC.log.append(a)
        return True

    def close(self):
        self.connected = False


def presence(cfg, cid=CID):
    FakeIPC.log, FakeIPC.fail = [], False
    bus = EventBus()
    inst = {"name": "Home", "mc_version": "1.21.4", "loader": "", "type": "vanilla"}
    p = Presence(bus, lambda: cfg, lambda: cid, lambda i: inst, factory=FakeIPC, clock=lambda: 1000.0)
    return p, bus


def test_presence_off_by_default_and_without_client_id():
    p, bus = presence({"discord_rpc": False, "discord_detail": "minimal"})
    bus.emit("game", {"instance_id": "a", "state": "running"})
    assert p._step() is None and FakeIPC.log == [] and p.status()["state"] == "off"
    p, bus = presence({"discord_rpc": True, "discord_detail": "minimal"}, cid="")
    assert p.status() == {"configured": False, "enabled": True, "state": "not_configured", "message": ""}
    assert p._step() is None and FakeIPC.log == []


def test_presence_follows_the_game_and_clears_when_it_ends():
    p, bus = presence({"discord_rpc": True, "discord_detail": "full"})
    p._on_game("game", {"instance_id": "a", "state": "preparing"})
    assert p._step() == CHECK and FakeIPC.log[-1]["details"] == "In the launcher"   # just the launcher while preparing
    p._on_game("game", {"instance_id": "a", "state": "running"})
    p._step()
    assert FakeIPC.log[-1]["details"] == "Playing Home" and p.status()["state"] == "connected"
    p._on_game("game", {"instance_id": "a", "state": "stopped"})
    p._step()
    assert FakeIPC.log[-1]["details"] == "In the launcher" and p.status()["state"] == "connected"


def test_presence_retries_with_backoff_while_discord_is_closed():
    p, bus = presence({"discord_rpc": True, "discord_detail": "minimal"})
    FakeIPC.fail = True
    p._on_game("game", {"instance_id": "a", "state": "running"})
    assert p._step() == 3 and p._step() == 5 and p.status()["state"] == "unavailable"
    FakeIPC.fail = False
    assert p._step() == CHECK and p.status()["state"] == "connected"


def test_presence_picks_up_discord_opened_after_the_launcher_and_after_a_restart():
    p, bus = presence({"discord_rpc": True, "discord_detail": "minimal"})
    FakeIPC.fail = True
    assert p._step() == 3 and p.status()["state"] == "unavailable"   # Discord not running yet
    FakeIPC.fail = False
    assert p._step() == CHECK and p.status()["state"] == "connected"  # opened later: picked up on the next try
    FakeIPC.fail = True
    assert p._step() == 3 and p.status()["state"] == "unavailable"   # Discord closed: noticed at the next check
    FakeIPC.fail = False
    assert p._step() == CHECK and p.status()["state"] == "connected" # and again once it is back
