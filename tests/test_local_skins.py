"""Custom skins for offline profiles: checks, storage, routing by account type, cleanup."""
import base64
import struct
import zlib

import pytest

from vortexmc.core.errors import NotFoundError, ValidationError
from vortexmc.services.accounts import Accounts
from vortexmc.services.local_skins import LocalSkins, SkinRouter, check_png_skin


def png(w=64, h=64):
    def chunk(kind, data):
        return struct.pack(">I", len(data)) + kind + data + struct.pack(">I", zlib.crc32(kind + data))
    raw = b"".join(b"\x00" + b"\x7f\x20\x20\xff" * w for _ in range(h))
    return (b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", w, h, 8, 6, 0, 0, 0))
            + chunk(b"IDAT", zlib.compress(raw)) + chunk(b"IEND", b""))


b64 = lambda data: base64.b64encode(data).decode()


class Remote:
    def __init__(self):
        self.calls = []

    def __getattr__(self, name):
        return lambda *a, **k: self.calls.append(name) or name


@pytest.fixture
def env(tmp_path):
    accounts = Accounts(tmp_path / "accounts.json")
    accounts.add_offline("Steve_Test")
    oid = accounts.list()["accounts"][0]["id"]
    accounts.save_microsoft({"uuid": "u" * 32, "name": "Online"})
    mid = next(a["id"] for a in accounts.list()["accounts"] if a["type"] == "microsoft")
    published = []
    local = LocalSkins(tmp_path / "skins_local", accounts, lambda: published.append(1))
    return accounts, local, oid, mid, published, tmp_path


def test_png_checks():
    assert check_png_skin(b64(png()))[:8] == b"\x89PNG\r\n\x1a\n"
    assert check_png_skin(b64(png(64, 32)))
    for bad, msg in ((b64(png(128, 128)), "64x64"), (b64(b"GIF89a" + b"\0" * 40), "PNG"), ("not base64!!", "read"),
                     (b64(b"\x89PNG\r\n\x1a\n" + b"\0" * (300 * 1024)), "too large")):
        with pytest.raises(ValidationError, match=msg):
            check_png_skin(bad)


def test_upload_view_variant_reset(env):
    accounts, local, oid, _mid, published, tmp = env
    assert local.profile(oid)["skin"] is None and local.head(oid) is None
    prof = local.upload(oid, b64(png()), "slim")
    assert prof["skin"] and prof["variant"] == "slim" and prof["local"] and prof["capes"] == []
    url = accounts.get(oid)["skin_url"]
    assert url.startswith("local:") and published
    local.upload(oid, b64(png(64, 32)), "classic")
    assert accounts.get(oid)["skin_url"] != url                     # a new picture busts every cached face
    assert local.set_variant(oid, "slim")["variant"] == "slim"
    with pytest.raises(ValidationError):
        local.set_variant(oid, "wide")
    assert local.reset(oid)["skin"] is None and not accounts.get(oid).get("skin_url")
    assert not any((tmp / "skins_local").glob("*.png"))
    with pytest.raises(ValidationError):
        local.set_variant(oid, "slim")                              # nothing to restyle


def test_a_swapped_file_is_ignored(env):
    _a, local, oid, *_rest, tmp = env
    local.upload(oid, b64(png()), "classic")
    (tmp / "skins_local" / f"{oid}.png").write_bytes(b"<html>not a skin</html>")
    assert local.profile(oid)["skin"] is None


def test_router_sends_by_account_type(env):
    accounts, local, oid, mid, *_ = env
    remote = Remote()
    router = SkinRouter(accounts, local, remote)
    assert router.profile(oid)["local"] is True
    assert router.profile(mid) == "profile" and remote.calls == ["profile"]
    with pytest.raises(ValidationError):
        local.upload(mid, b64(png()), "classic")                    # Microsoft skins never go to the local store
    with pytest.raises(ValidationError):
        router.set_cape(oid, "x")
    with pytest.raises(NotFoundError):
        router.profile("gone")
    router.upload(oid, b64(png()), "classic")
    router.forget(oid)
    assert local.profile(oid)["skin"] is None


def test_api_wiring_offline_mode(ctx):
    from vortexmc.api import Api
    api = Api(ctx)
    acc = api.add_offline_account("Alex_Test")["data"]["accounts"][0]
    up = api.upload_skin(acc["id"], b64(png()), "classic")
    assert up["ok"] and up["data"]["skin"]
    assert api.get_account_skin(acc["id"])["data"]["data"]
    assert api.remove_account(acc["id"])["ok"]
    assert not any((ctx.paths.root / "skins_local").glob("*.png"))


def test_an_offline_cape_is_stored_checked_shown_in_look_and_removed_with_the_profile(env):
    from vortexmc.services.local_skins import SkinRouter
    accounts, local, oid, mid, published, tmp = env
    router = SkinRouter(accounts, local, Remote())
    assert local.cape_path(oid) is None and router.look(accounts.get(oid)) == {}
    for bad in (png(64, 64), png(63, 32), b"GIF89a" + b"\0" * 40):
        with pytest.raises(ValidationError):
            local.set_cape_png(oid, "x", bad)
    local.set_cape_png(oid, "mojang", png(64, 32))
    assert accounts.get(oid)["cape"] == "mojang" and local.profile(oid)["cape_id"] == "mojang" and published
    look = router.look(accounts.get(oid))                           # a cape alone is a look: no skin, still handed to the game
    assert look["skin"] == "" and look["cape"] == str(tmp / "skins_local" / f"{oid}.cape.png")
    local.upload(oid, b64(png()), "slim")
    assert router.look(accounts.get(oid))["model"] == "slim" and router.look(accounts.get(oid))["cape"]
    with pytest.raises(ValidationError):
        local.set_cape_png(mid, "mojang", png(64, 32))              # a Microsoft profile has its own cape
    local.set_cape_png(oid, None, None)
    assert local.cape_path(oid) is None and accounts.get(oid)["cape"] is None
    local.set_cape_png(oid, "mojang", png(128, 64))                 # scaled-up capes are fine
    local.forget(oid)
    assert not any((tmp / "skins_local").glob("*.png"))
