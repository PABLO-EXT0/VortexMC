"""Horizon offline skins: what the game's environment gets for an offline name, an Ely.by name and a signed-in account."""
import base64
import hashlib
import json

from fakeely import png
from test_horizon import posix, prepared, run_game, setup, trust_test_key  # noqa: F401  (Horizon's fixtures and helpers)


def client_env(s):
    return json.loads((s.h.build_dir(s.h.build()["id"]) / "client.env").read_text())


@posix
def test_an_offline_name_hands_its_skin_to_horizon(setup):
    prepared(setup)
    setup.game.accounts.add_offline("Steve")
    steve = setup.game.accounts.active()["id"]
    made = setup.api.create_instance({"type": "horizon"})["data"]
    assert run_game(setup, made["id"]) == "stopped"
    assert client_env(setup) == {}                                    # no custom skin: nothing is passed
    assert setup.api.upload_skin(steve, base64.b64encode(png()).decode(), "slim")["ok"]
    assert run_game(setup, made["id"]) == "stopped"
    env = client_env(setup)
    assert env == {"HORIZON_OFFLINE_SKIN": str(setup.game.ctx.paths.root / "skins_local" / f"{steve}.png"), "HORIZON_OFFLINE_SKIN_MODEL": "slim"}
    assert (setup.game.ctx.paths.root / "skins_local" / f"{steve}.png").read_bytes() == png()
    argv = (setup.h.build_dir(setup.h.build()["id"]) / "client.argv").read_text().splitlines()[-1]
    assert "skin" not in argv.lower()                                 # an environment hand-over, never an option Horizon did not list
    text = " ".join(e["text"] for e in setup.game.launcher.console(made["id"]))
    assert "Offline skin handed to Horizon" in text


@posix
def test_an_ely_by_name_plays_offline_in_horizon_with_its_ely_by_skin(setup):
    prepared(setup)
    ely = setup.game.accounts.save_signed_in("elyby", {"name": "ElySteve", "uuid": "e" * 32, "needs_login": False})
    folder = setup.game.ctx.paths.root / "skins_ely"
    folder.mkdir(parents=True)
    (folder / f"{ely['id']}.png").write_bytes(png())
    setup.game.accounts.update(ely["id"], {"skin_url": "ely:" + hashlib.sha1(png()).hexdigest()[:12], "variant": "classic"})
    made = setup.api.create_instance({"type": "horizon"})["data"]
    assert run_game(setup, made["id"]) == "stopped"
    env = client_env(setup)
    assert env["HORIZON_OFFLINE_SKIN"] == str(folder / f"{ely['id']}.png") and env["HORIZON_OFFLINE_SKIN_MODEL"] == "classic"
    folder_game = setup.game.instances.game_dir(made["id"])
    assert (folder_game / "horizon-player.txt").read_text() == "name:ElySteve\n"     # Horizon has no Ely.by sign-in: it plays under the name
    argv = (setup.h.build_dir(setup.h.build()["id"]) / "client.argv").read_text()
    assert "--session-stdin" not in argv and "ELYTOKEN" not in argv


@posix
def test_a_session_brings_its_own_skin_so_nothing_is_handed_over(setup):
    prepared(setup)
    owner = next(a for a in setup.game.accounts.list()["accounts"] if a["type"] == "microsoft")
    setup.game.accounts.set_active(owner["id"])
    made = setup.api.create_instance({"type": "horizon"})["data"]
    assert run_game(setup, made["id"]) == "stopped"
    assert client_env(setup) == {}


def test_horizon_env_carries_a_cape_with_or_without_a_skin():
    from vortexmc.services.horizon import offline_skin_env
    assert offline_skin_env({"skin": "/s.png", "model": "slim", "cape": "/c.png"}) == {"HORIZON_OFFLINE_SKIN": "/s.png", "HORIZON_OFFLINE_SKIN_MODEL": "slim", "HORIZON_OFFLINE_CAPE": "/c.png"}
    assert offline_skin_env({"skin": "", "model": "classic", "cape": "/c.png"}) == {"HORIZON_OFFLINE_CAPE": "/c.png"}
    assert offline_skin_env({}) == {} and offline_skin_env(None) == {}


@posix
def test_a_cape_alone_and_with_a_skin_reaches_a_running_horizon(setup):
    import struct, zlib
    prepared(setup)
    setup.game.accounts.add_offline("Capey")
    aid = setup.game.accounts.active()["id"]
    chunk = lambda k, b: struct.pack(">I", len(b)) + k + b + struct.pack(">I", zlib.crc32(k + b))
    cape = b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", 64, 32, 8, 6, 0, 0, 0)) + chunk(b"IDAT", zlib.compress(b"".join(b"\x00" + b"\x20" * 256 for _ in range(32)))) + chunk(b"IEND", b"")
    setup.game.skins.local.set_cape_png(aid, "mojang", cape)
    made = setup.api.create_instance({"type": "horizon"})["data"]
    assert run_game(setup, made["id"]) == "stopped"
    root = setup.game.ctx.paths.root / "skins_local"
    assert client_env(setup) == {"HORIZON_OFFLINE_CAPE": str(root / f"{aid}.cape.png")}
    assert setup.api.upload_skin(aid, base64.b64encode(png()).decode(), "classic")["ok"]
    assert run_game(setup, made["id"]) == "stopped"
    assert set(client_env(setup)) == {"HORIZON_OFFLINE_SKIN", "HORIZON_OFFLINE_SKIN_MODEL", "HORIZON_OFFLINE_CAPE"}
