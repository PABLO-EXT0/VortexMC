"""Content rules, the web client and search, against a local fake Modrinth/CurseForge."""
import json
from urllib.parse import parse_qs, urlsplit

import pytest

from contentfx import cf_mod, j, modrinth_hit, search, world  # noqa: F401
from vortexmc.core.errors import NetworkError, NotFoundError, ValidationError
from vortexmc.services.apicache import ApiCache
from vortexmc.services.content_types import (download_host_ok, hit_compatible, loaders_for, page_host_ok, pick_best,
                                             safe_filename)
from vortexmc.services.modrinth import build_facets
from vortexmc.services.webapi import WebApi


def test_facets_and_loader_rules():
    assert json.loads(build_facets("mod", "1.21.1", ["quilt", "fabric"], "adventure")) == [
        ["project_type:mod"], ["versions:1.21.1"], ["categories:quilt", "categories:fabric"], ["categories:adventure"]]
    assert json.loads(build_facets("datapack", "", [], "")) == [["project_type:mod"], ["categories:datapack"]]
    assert loaders_for("mod", "quilt") == ["quilt", "fabric"] and loaders_for("shader", "fabric") == []


def test_pick_best_prefers_release_then_loader_then_newest():
    v = lambda i, ch, date, loaders=("fabric",), ok=True: {"id": i, "channel": ch, "date": date, "loaders": list(loaders), "mc_versions": ["1.21.1"], "downloadable": ok}  # noqa: E731
    assert pick_best([v("old", "release", "2026-01"), v("new", "release", "2026-02"), v("beta", "beta", "2026-03")], "1.21.1", ["fabric"])["id"] == "new"
    assert pick_best([v("beta", "beta", "2026-03"), v("alpha", "alpha", "2026-04")], "1.21.1", ["fabric"])["id"] == "beta"
    assert pick_best([v("fab", "release", "2026-05"), v("quilt", "release", "2026-01", ("quilt",))], "1.21.1", ["quilt", "fabric"])["id"] == "quilt"
    assert pick_best([v("nodl", "release", "2026-05", ok=False), v("dl", "release", "2026-01")], "1.21.1", ["fabric"])["id"] == "dl"
    assert pick_best([v("x", "release", "2026-01", ("forge",))], "1.21.1", ["fabric"]) is None
    assert pick_best([v("x", "release", "2026-01")], "1.20", ["fabric"]) is None


def test_hit_compatibility_uses_exact_build_pairs_when_known():
    cf = {"builds": [["1.20.1", "forge"], ["1.21.1", "fabric"]]}
    assert hit_compatible(cf, "1.21.1", ["fabric"]) is True
    assert hit_compatible(cf, "1.21.1", ["forge"]) is False  # right loader, wrong version pair
    assert hit_compatible({"mc_versions": ["1.21.1"], "loaders": ["fabric"]}, "1.21.1", ["forge"]) is False
    assert hit_compatible({"mc_versions": []}, "", []) is None


@pytest.mark.parametrize("name", ["../x.jar", "a/b.jar", "a\\b.jar", ".hidden.jar", "x.exe", "x.jar.", "CON.jar", "x:y.jar", "", "x.jar ", ".jar"])
def test_unsafe_file_names_are_refused(name):
    with pytest.raises(ValidationError):
        safe_filename(name)


def test_hosts_are_checked():
    assert download_host_ok("https://cdn.modrinth.com/data/x/y.jar") and download_host_ok("https://edge.forgecdn.net/files/1/2/a.jar")
    assert not download_host_ok("http://cdn.modrinth.com/x.jar") and not download_host_ok("https://evilmodrinth.com/x.jar")
    assert not download_host_ok("https://modrinth.com.evil.example/x.jar") and not download_host_ok(None)
    assert page_host_ok("https://www.curseforge.com/minecraft/mc-mods/x") and not page_host_ok("https://example.com/")


def test_webapi_caches_serves_stale_offline_and_reads_errors(server, tmp_path):
    cache = ApiCache(tmp_path / "c.sqlite")
    api = WebApi("Test", server.base, cache, headers=lambda: {"x-api-key": "k"})
    server.files["/a"] = j({"n": 1})
    assert api.get("a", {"q": "1"}, ttl=60) == ({"n": 1}, False)
    assert api.get("a", {"q": "1"}, ttl=60) == ({"n": 1}, False)
    assert len([p for p, _ in server.seen if p.startswith("/a")]) == 1  # second call came from the cache
    assert server.seen[0][1]["x-api-key"] == "k" and server.seen[0][1]["user-agent"].startswith("VortexMC/")
    server.faults["/a"] = [503]
    assert api.get("a", {"q": "1"}, ttl=0.0001) == ({"n": 1}, True)  # outage: stale copy
    server.faults["/a"] = [503]
    with pytest.raises(NetworkError, match="problems"):
        api.get("a", {"q": "2"}, ttl=60)  # nothing cached for this one
    server.files["/bad"] = b"not json"
    with pytest.raises(NetworkError, match="invalid data"):
        api.get("bad")
    server.faults["/limited"] = [429, 429]
    server.files["/limited"] = j({})
    with pytest.raises(NetworkError, match="rate limiting"):
        api.get("limited")
    with pytest.raises(NotFoundError):
        api.get("missing")


def test_search_merges_dedupes_and_sends_the_right_params(world):
    w, s = world, world.server
    s.files["/v2/search"] = j({"hits": [modrinth_hit(), modrinth_hit("ZZZ", "zeta")], "total_hits": 2})
    s.files["/v1/mods/search"] = j({"data": [cf_mod(), cf_mod(8, "other")], "pagination": {"totalCount": 2}})
    res = search(w, query="alp")
    slugs = [(h["source"], h["slug"]) for h in res["hits"]]
    assert ("modrinth", "alpha") in slugs and ("curseforge", "alpha") not in slugs  # same slug: one card
    assert next(h for h in res["hits"] if h["slug"] == "alpha")["also"] == ["curseforge"]
    assert res["errors"] == [] and res["has_more"] is False
    m_query = parse_qs(urlsplit(next(p for p, _ in s.seen if p.startswith("/v2/search"))).query)
    assert m_query["limit"] == ["10"] and json.loads(m_query["facets"][0])[1] == ["versions:1.21.1"]
    cf_seen = next((p, h) for p, h in s.seen if p.startswith("/v1/mods/search"))
    q = parse_qs(urlsplit(cf_seen[0]).query)
    assert (q["classId"], q["gameId"], q["gameVersion"], q["modLoaderType"], q["searchFilter"]) == (["6"], ["432"], ["1.21.1"], ["4"], ["alp"])
    assert cf_seen[1]["x-api-key"] == "secret-key"


def test_search_without_a_key_still_returns_modrinth_and_says_so(world):
    world.cf_key["value"] = ""
    world.server.files["/v2/search"] = j({"hits": [modrinth_hit()], "total_hits": 1})
    res = search(world)
    assert len(res["hits"]) == 1 and res["errors"][0]["code"] == "not_configured"
    assert not any(p.startswith("/v1/") for p, _ in world.server.seen)
    only_cf = search(world, sources=["curseforge"])
    assert only_cf["hits"] == [] and only_cf["errors"][0]["source"] == "curseforge"


def test_one_source_failing_does_not_lose_the_other(world):
    world.server.files["/v2/search"] = j({"hits": [modrinth_hit()], "total_hits": 1})
    world.server.faults["/v1/mods/search"] = [500, 500]
    res = search(world)
    assert [h["source"] for h in res["hits"]] == ["modrinth"]
    assert res["errors"] == [{"source": "curseforge", "code": "network", "message": res["errors"][0]["message"]}]


def test_incompatible_results_are_marked_not_hidden_when_asked(world):
    world.server.files["/v2/search"] = j({"hits": [modrinth_hit()], "total_hits": 1})
    world.server.files["/v1/mods/search"] = j({"data": [cf_mod(9, "legacy", (("1.12.2", 1),))], "pagination": {"totalCount": 1}})
    res = search(world, show_incompatible=True)
    by = {h["slug"]: h["compatible"] for h in res["hits"]}
    assert by == {"alpha": True, "legacy": False}
    strict = search(world)
    assert all(h["compatible"] is True for h in strict["hits"])


def test_paging_and_totals(world):
    world.server.files["/v2/search"] = j({"hits": [modrinth_hit()], "total_hits": 40})
    world.server.files["/v1/mods/search"] = j({"data": [cf_mod()], "pagination": {"totalCount": 5}})
    res = search(world, page=1)
    assert res["has_more"] is True and res["total"] == 45
    offs = [parse_qs(urlsplit(p).query)["offset" if "/v2/" in p else "index"] for p, _ in world.server.seen if "search" in p]
    assert offs == [["10"], ["10"]] or sorted(offs) == [["10"], ["10"]]
