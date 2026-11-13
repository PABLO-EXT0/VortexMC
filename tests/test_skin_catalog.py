"""Skin catalogs (LabyMod, Critical), capes and saved skins, against the local fake server: the live sites are not reached."""
import base64
import json
import struct
import zlib

import pytest

from vortexmc.api import Api
from vortexmc.core.errors import NetworkError, ValidationError
from vortexmc.services.apicache import ApiCache
from vortexmc.services.saved_skins import SavedSkins
from vortexmc.services.skin_catalog import REPO, SkinCatalog


def png(w=64, h=64):
    def chunk(kind, body):
        return struct.pack(">I", len(body)) + kind + body + struct.pack(">I", zlib.crc32(kind + body))
    rows = b"".join(b"\x00" + b"\x7f\x20\x20\xff" * w for _ in range(h))
    return b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", w, h, 8, 6, 0, 0, 0)) + chunk(b"IDAT", zlib.compress(rows)) + chunk(b"IEND", b"")


b64 = lambda data: base64.b64encode(data).decode()
H = ["a" * 32, "b" * 32, "c" * 32]
RESULTS = [{"image_hash": H[0], "tags": "red hoodie red", "use_count": 90, "slim": False},
           {"image_hash": H[1], "tags": "blue cat", "use_count": 5, "slim": True},
           {"image_hash": "zz", "tags": "bad hash", "use_count": 1}]


@pytest.fixture
def cat(server, tmp_path):
    b = server.base
    server.files["/laby/search/textures/skin"] = json.dumps({"results": RESULTS}).encode()
    server.files["/laby/tags"] = json.dumps([{"id": 7, "name": "cat", "use_count": 3}]).encode()
    server.files["/laby/tag/7"] = json.dumps([RESULTS[1]]).encode()
    tree = [{"path": f"skin/{c}/{n}.png", "type": "blob"} for c, n in (("A", "Alpha"), ("B", "Beta"), ("B", "Bravo"))]
    server.files["/gh/repos/" + REPO + "/git/trees/main"] = json.dumps({"tree": tree + [{"path": "skin/A", "type": "tree"}, {"path": "README.md", "type": "blob"}]}).encode()
    for h in H[:2]:
        server.files[f"/tex/{h}.png"] = png()
    server.files[f"/raw/{REPO}/main/skin/A/Alpha.png"] = png()
    server.files["/raw/{}/main/skin/A/Wide.png".format(REPO)] = png(128, 128)
    server.files["/mojang/cape1"] = png(64, 32)
    return SkinCatalog(ApiCache(tmp_path / "c.db"), {"laby": b + "/laby", "laby_texture": b + "/tex", "github": b + "/gh", "raw": b + "/raw", "mojang": b + "/mojang"})


def test_laby_lists_valid_skins_with_clean_names_and_an_address_built_here(cat, server):
    got = cat.laby()
    assert [s["id"] for s in got["skins"]] == H[:2]          # the bad hash is dropped
    assert got["skins"][0]["name"] == "red hoodie" and got["skins"][0]["uses"] == 90 and got["skins"][1]["slim"] is True
    assert got["skins"][0]["url"] == f"{server.base}/tex/{H[0]}.png" and got["next_offset"] == 10 and got["has_more"] is False


def test_laby_filters_by_tag_arms_and_refuses_too_many_terms(cat):
    assert [s["id"] for s in cat.laby(search="cat")["skins"]] == [H[1]]          # a known tag: its own feed
    assert [s["id"] for s in cat.laby(search="red")["skins"]] == [H[0]]          # not a tag: scan the feed's tags
    assert [s["id"] for s in cat.laby(model="slim")["skins"]] == [H[1]]
    assert [s["id"] for s in cat.laby(model="classic")["skins"]] == [H[0]]
    with pytest.raises(ValidationError):
        cat.laby(search="a,b,c,d,e,f")


def test_laby_answers_are_cached_and_a_stale_copy_stands_in_offline(cat, server):
    cat.laby()
    cat.laby()
    assert server.hits["/laby/search/textures/skin"] == 1
    server.files.pop("/laby/search/textures/skin")
    cat.cache._run("UPDATE api_cache SET fetched = 0")           # everything is now stale
    assert [s["id"] for s in cat.laby()["skins"]] == H[:2]
    with pytest.raises(NetworkError):
        cat.laby(order="latest")                                  # never cached, and the site is gone


def test_critical_lists_only_catalog_pngs_sorted_and_searches_and_pages(cat):
    got = cat.critical()
    assert [s["name"] for s in got["skins"]] == ["Alpha", "Beta", "Bravo"] and got["total"] == 3
    assert [s["name"] for s in cat.critical(search="br")["skins"]] == ["Bravo"]
    page = cat.critical(offset=1, size=1)
    assert [s["name"] for s in page["skins"]] == ["Beta"] and page["has_more"] is True and cat.critical(offset=2, size=1)["has_more"] is False


def test_textures_come_only_from_catalog_bases_and_are_checked(cat, server):
    assert base64.b64decode(cat.texture(f"{server.base}/tex/{H[0]}.png")).startswith(b"\x89PNG")
    assert cat.texture(f"{server.base}/raw/{REPO}/main/skin/A/Alpha.png")
    assert cat.texture(f"{server.base}/mojang/cape1", "cape")
    for bad in ("https://evil.example/x.png", f"{server.base}/other/x.png", f"{server.base}/raw/other/repo/x.png",
                f"{server.base}/tex/../x.png", f"{server.base}/tex/%2e%2e/x.png", None, 5):
        with pytest.raises(ValidationError):
            cat.texture(bad)
    with pytest.raises(ValidationError):
        cat.texture(f"{server.base}/raw/{REPO}/main/skin/A/Wide.png")      # 128x128 is not a skin
    with pytest.raises(ValidationError):
        cat.texture(f"{server.base}/tex/{H[0]}.png", "other")


def test_capes_have_ids_names_and_a_mojang_address(cat, server):
    capes = cat.capes()
    assert len(capes) > 20 and capes[0]["url"].startswith(server.base + "/mojang/") and len({c["id"] for c in capes}) == len(capes)


def test_saved_skins_keep_a_checked_png_and_delete_by_id_only(tmp_path):
    s = SavedSkins(tmp_path / "saved")
    row = s.save("  My   skin ", b64(png()), "slim")
    assert row["name"] == "My skin" and row["variant"] == "slim"
    assert [r["id"] for r in s.list()] == [row["id"]] and s.list()[0]["data"] == b64(png())
    for bad in (("", b64(png()), "classic"), ("x", b64(png(32, 32)), "classic"), ("x", "!!", "classic"), ("x", b64(png()), "wide")):
        with pytest.raises(ValidationError):
            s.save(*bad)
    for bad in ("../index", "zz", row["id"] + "0", "000000000000"):
        with pytest.raises(Exception):
            s.delete(bad)
    s.delete(row["id"])
    assert s.list() == [] and sorted(p.name for p in (tmp_path / "saved").iterdir()) == ["index.json"]


def test_cape_png_comes_from_the_catalog_by_id_only(cat, server):
    server.files["/mojang/" + cat.capes()[0]["url"].rsplit("/", 1)[1]] = png(64, 32)
    assert cat.cape_png("minecon2011").startswith(b"\x89PNG")
    with pytest.raises(ValidationError):
        cat.cape_png("../x")


def test_the_bridge_exposes_the_catalog_saved_skins_and_refuses_bad_input(ctx, server):
    api = Api(ctx)
    assert api.skin_catalog("nope")["ok"] is False and api.skin_catalog("laby", search=5)["ok"] is False
    assert api.skin_texture("https://evil.example/x.png")["ok"] is False
    assert api.skin_capes()["data"][0]["id"] == "minecon2011"
    saved = api.save_skin("Pic", b64(png()), "classic")["data"]
    assert api.list_saved_skins()["data"][0]["id"] == saved["id"] and api.delete_saved_skin(saved["id"])["ok"] and api.list_saved_skins()["data"] == []
    assert api.delete_saved_skin("../x")["ok"] is False


def test_an_offline_profile_wears_a_catalog_cape_through_the_bridge(ctx, server, monkeypatch):
    api = Api(ctx)
    api._game.accounts.add_offline("Capey")
    aid = api._game.accounts.active()["id"]
    cape = api._game.skin_catalog
    monkeypatch.setattr(cape, "cape_png", lambda cid: png(64, 32))
    got = api.set_offline_cape(aid, "mojang")["data"]
    assert got["cape_id"] == "mojang" and api.get_skin_profile(aid)["data"]["cape_id"] == "mojang"
    assert api._game.skins.look(api._game.accounts.get(aid))["cape"].endswith(f"{aid}.cape.png")
    assert api.set_offline_cape(aid, None)["data"]["cape_id"] is None
    assert api.set_offline_cape("../x", "mojang")["ok"] is False
