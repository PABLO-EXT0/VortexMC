"""The local skin server the game asks (through authlib-injector) for an offline player's skin."""
import base64
import json
import urllib.request

from vortexmc.services.accounts import offline_uuid
from vortexmc.services.offline_skin_server import OfflineSkinServer

PNG = b"\x89PNG\r\n\x1a\nfake"


def get(url):
    with urllib.request.urlopen(url, timeout=5) as r:
        return r.status, r.read()


def test_the_game_gets_the_registered_skin_and_model(tmp_path):
    skin = tmp_path / "s.png"
    skin.write_bytes(PNG)
    uuid = offline_uuid("Steve")
    root = OfflineSkinServer().register(uuid, "Steve", str(skin), "slim")
    assert root.startswith("http://127.0.0.1:")
    assert json.loads(get(root)[1])["meta"]["serverName"] == "VortexMC"
    status, body = get(f"{root}/sessionserver/session/minecraft/profile/{uuid}?unsigned=true")
    profile = json.loads(body)
    tex = json.loads(base64.b64decode(profile["properties"][0]["value"]))["textures"]["SKIN"]
    assert (status, profile["name"], tex["metadata"]["model"]) == (200, "Steve", "slim")
    assert get(tex["url"]) == (200, PNG)


def test_unknown_players_get_nothing(tmp_path):
    root = OfflineSkinServer().register("a" * 32, "A", str(tmp_path / "x.png"), "classic")
    assert get(f"{root}/sessionserver/session/minecraft/profile/{'b' * 32}")[0] == 204
