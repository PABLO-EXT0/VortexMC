"""M11: the server list (servers.dat) and the status ping, against a local fake server."""
import base64
import json
import socket
import threading

import pytest

from vortexmc.api import Api
from vortexmc.core import nbt
from vortexmc.core.errors import ValidationError
from vortexmc.services import server_ping
from worldfx import game, inst  # noqa: F401  (fixtures)


def test_server_list_round_trip_keeps_other_fields(game, inst):
    path = game.instances.game_dir(inst["id"]) / "servers.dat"
    path.write_bytes(nbt.dumps("", {"servers": nbt.NbtList([{"name": "Home", "ip": "mc.example.com", "acceptTextures": nbt.Byte(1)}], 10)}))
    assert game.servers.list(inst["id"]) == [{"index": 0, "name": "Home", "address": "mc.example.com", "hidden": False, "icon": ""}]
    rows = game.servers.add(inst["id"], "Lan", "192.168.1.5:25566")
    assert [r["address"] for r in rows] == ["mc.example.com", "192.168.1.5:25566"]
    assert (path.parent / "servers.dat_old").is_file()
    _, root = nbt.loads(path.read_bytes())
    assert type(root["servers"][0]["acceptTextures"]) is nbt.Byte and root["servers"].elem == 10
    rows = game.servers.update(inst["id"], 1, "Lan 2", "[::1]")
    assert rows[1] == {"index": 1, "name": "Lan 2", "address": "[::1]", "hidden": False, "icon": ""}
    assert [r["name"] for r in game.servers.remove(inst["id"], 0)] == ["Lan 2"]
    with pytest.raises(ValidationError):
        game.servers.remove(inst["id"], 5)


def test_server_list_starts_empty_and_survives_a_bad_file(game, inst):
    assert game.servers.list(inst["id"]) == []
    assert game.servers.add(inst["id"], "First", "play.example.com:25565")[0]["address"] == "play.example.com"
    (game.instances.game_dir(inst["id"]) / "servers.dat").write_bytes(b"garbage")
    with pytest.raises(ValidationError):
        game.servers.list(inst["id"])


def test_server_icon_must_be_a_png(game, inst):
    import base64
    good = base64.b64encode(b"\x89PNG\r\n\x1a\n" + b"0" * 10).decode()
    path = game.instances.game_dir(inst["id"]) / "servers.dat"
    path.write_bytes(nbt.dumps("", {"servers": nbt.NbtList([{"name": "a", "ip": "x", "icon": good}, {"name": "b", "ip": "y", "icon": base64.b64encode(b"<svg>").decode()}], 10)}))
    rows = game.servers.list(inst["id"])
    assert rows[0]["icon"] == f"data:image/png;base64,{good}" and rows[1]["icon"] == ""


@pytest.mark.parametrize("text,expected", [("mc.example.com", ("mc.example.com", 25565)), ("a.b:1234", ("a.b", 1234)), ("[::1]", ("::1", 25565)),
                                           ("[2001:db8::1]:25570", ("2001:db8::1", 25570)), ("  host  ", ("host", 25565))])
def test_parse_address_good(text, expected):
    assert server_ping.parse_address(text) == expected


@pytest.mark.parametrize("text", ["", "   ", "a:b", "a:0", "a:70000", "::1", "[::1", "[nope]", "a b", "a/b", "http://x", "x@y", None, 5, "a" * 300])
def test_parse_address_bad(text):
    with pytest.raises(ValidationError):
        server_ping.parse_address(text)


def test_motd_is_flattened_to_plain_text():
    rich = {"text": "§aHello ", "extra": [{"text": "wor", "bold": True}, "ld", {"extra": [{"text": "!"}]}]}
    assert server_ping.flatten(rich, [200]) == "Hello world!"
    assert server_ping.flatten("x" * 1000, [50]) == "x" * 50
    assert server_ping.flatten(42, [50]) == ""
    deep = {"text": "a"}
    for _ in range(50):
        deep = {"text": "", "extra": [deep]}
    assert server_ping.flatten(deep, [50]) == ""


def varint(n):
    return server_ping._varint(n)


class FakeServer:
    """A one-shot Minecraft status server on localhost."""
    def __init__(self, reply, mode="ok"):
        self.reply, self.mode = reply, mode
        self.sock = socket.socket()
        self.sock.bind(("127.0.0.1", 0))
        self.sock.listen(4)
        self.port = self.sock.getsockname()[1]
        threading.Thread(target=self.run, daemon=True).start()

    def run(self):
        while True:
            try:
                c, _ = self.sock.accept()
            except OSError:
                return
            with c:
                try:
                    c.settimeout(2)
                    if self.mode == "silent":
                        c.recv(4096)
                        threading.Event().wait(5)
                        continue
                    if self.mode == "junk":
                        c.recv(4096)
                        c.sendall(b"HTTP/1.1 200 OK\r\n\r\n")
                        continue
                    if self.mode == "huge":
                        c.recv(4096)
                        c.sendall(varint(50_000_000) + b"\x00")
                        continue
                    c.recv(4096)
                    text = json.dumps(self.reply).encode()
                    body = varint(0) + varint(len(text)) + text
                    c.sendall(varint(len(body)) + body)
                    data = c.recv(64)
                    if data:
                        c.sendall(data)
                except OSError:
                    pass

    def close(self):
        self.sock.close()


def test_ping_reads_a_status_reply():
    icon = "data:image/png;base64,iVBORw0KGgo="
    srv = FakeServer({"version": {"name": "Paper 1.21.4", "protocol": 769}, "players": {"online": 3, "max": 20},
                      "description": {"text": "Hi ", "extra": [{"text": "there"}]}, "favicon": icon})
    try:
        r = server_ping.ping(f"127.0.0.1:{srv.port}")
    finally:
        srv.close()
    assert r["ok"] and r["motd"] == "Hi there" and r["online"] == 3 and r["max"] == 20 and r["version"] == "Paper 1.21.4"
    assert r["favicon"] == icon and r["latency_ms"] >= 1


def test_ping_cleans_hostile_replies():
    srv = FakeServer({"version": {"name": "x" * 500}, "players": {"online": "many", "max": True}, "description": "<script>alert(1)</script>",
                      "favicon": "data:image/svg+xml;base64,PHN2Zz4="})
    try:
        r = server_ping.ping(f"127.0.0.1:{srv.port}")
    finally:
        srv.close()
    assert r["ok"] and len(r["version"]) == 40 and r["online"] is None and r["max"] is None and r["favicon"] == ""
    assert r["motd"] == "<script>alert(1)</script>"   # plain text: the UI shows it with textContent only


@pytest.mark.parametrize("mode", ["junk", "huge"])
def test_ping_survives_servers_that_answer_badly(mode):
    srv = FakeServer({}, mode)
    try:
        r = server_ping.ping(f"127.0.0.1:{srv.port}", timeout=1)
    finally:
        srv.close()
    assert not r["ok"] and "Minecraft server" in r["error"]


def test_ping_failures_are_plain_sentences():
    srv = FakeServer({}, "silent")
    try:
        assert "No answer" in server_ping.ping(f"127.0.0.1:{srv.port}", timeout=0.5)["error"]
    finally:
        srv.close()
    free = socket.socket()
    free.bind(("127.0.0.1", 0))
    port = free.getsockname()[1]
    free.close()
    assert not server_ping.ping(f"127.0.0.1:{port}", timeout=1)["ok"]
    assert "address" in server_ping.ping("a b")["error"]


def test_api_pings_only_listed_servers(ctx):
    api = Api(ctx)
    iid = api._game.instances.create("P", "1.21.4")["id"]
    srv = FakeServer({"description": "ok", "players": {"online": 1, "max": 2}})
    try:
        api.add_server(iid, "Local", f"127.0.0.1:{srv.port}")
        res = api.ping_servers(iid)["data"]
        assert res["0"]["ok"] and res["0"]["motd"] == "ok"
        assert api.ping_servers(iid, [7])["data"] == {}
        assert not api.ping_servers(iid, "all")["ok"]
    finally:
        srv.close()


