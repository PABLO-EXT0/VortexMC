"""Prefetch: metadata only, capped, cancellable, cached with ETags, quiet when disabled or rate limited."""
import time

import pytest

import json

from contentfx import JAR, j, publish_alpha as _publish, run_install, world  # noqa: F401  (world is a fixture)
from vortexmc.core.errors import ValidationError
from vortexmc.services import prefetch as pf
from vortexmc.services.apicache import ApiCache
from vortexmc.services.mod_updates import ModUpdates
from vortexmc.services.mods import Mods
from vortexmc.services.modrinth import Modrinth
from vortexmc.services.prefetch import Prefetcher
from vortexmc.services.trash import Trash
from vortexmc.core.audit import AuditLog

def publish_alpha(w):
    _publish(w)
    w.server.files["/cdn/AAA-1.0.jar"] = JAR
    for v in json.loads(w.server.files["/v2/project/AAA/version"]):
        w.server.files[f"/v2/version/{v['id']}"] = j(v)


REF = {"source": "modrinth", "project_id": "AAA", "kind": "mod", "mc_version": "1.21.1", "loader": "fabric"}


def make(world, settings=None):  # noqa: F811
    cfg = {"prefetch": True, "lite": False, **(settings or {})}
    trash = Trash(world.paths, AuditLog(world.paths.audit_file), lambda: {"keep_days": 7, "max_mb": 64}, None, lambda i: False)
    mods = Mods(world.instances, world.content.store, world.content.snapshots, lambda i: False, trash)
    p = Prefetcher(world.content, ModUpdates(world.content, mods), world.instances, lambda: cfg, host_ok=lambda url: True)
    return p, cfg


def settle(p, timeout=5):
    end = time.time() + timeout
    while p._jobs and time.time() < end:
        time.sleep(0.01)
    assert not p._jobs


def hits(world):  # noqa: F811
    return world.server.hits.get("/v2/project/AAA/version", 0)


def test_prefetch_warms_the_cache_the_real_page_then_uses(world):
    publish_alpha(world)
    p, _ = make(world)
    assert p.request("discover", REF)["state"] == "queued"
    settle(p)
    assert hits(world) == 1
    world.content.versions("modrinth", "AAA", "mod", "1.21.1", "fabric", False)   # what opening the result does
    assert hits(world) == 1, "the page should have been served from the prefetched cache"


def test_repeat_requests_for_the_same_thing_are_not_doubled(world):
    publish_alpha(world)
    world.server.latency = 0.2
    p, _ = make(world)
    assert p.request("discover", REF)["state"] == "queued"
    assert p.request("discover", REF)["state"] == "pending"
    settle(p)
    assert hits(world) == 1


def test_leaving_cancels_jobs_that_have_not_started(world):
    publish_alpha(world)
    world.server.latency = 0.4
    p, _ = make(world)
    busy = [dict(REF, project_id=f"P{n}") for n in range(pf.MAX_CONCURRENT)]
    for ref in busy:
        assert p.request("discover", ref)["state"] == "queued"     # both workers are now busy
    waiting = dict(REF, project_id="WAIT")
    assert p.request("discover", waiting)["state"] == "queued"
    assert p.cancel("discover", waiting) is True and p.cancel("discover", waiting) is False
    settle(p)
    assert world.server.hits.get("/v2/project/WAIT/version", 0) == 0 and p.stats["cancelled"] == 1


def test_at_most_two_run_at_once(world):
    publish_alpha(world)
    world.server.latency = 0.15
    p, _ = make(world)
    running, peak = [0], [0]
    real = world.content.versions

    def spy(*a, **k):
        running[0] += 1
        peak[0] = max(peak[0], running[0])
        try:
            return real(*a, **k)
        finally:
            running[0] -= 1
    world.content.versions = spy
    for n in range(8):
        p.request("discover", dict(REF, project_id=f"P{n}"))
    settle(p, 10)
    assert peak[0] == pf.MAX_CONCURRENT


def test_per_minute_budget(world, monkeypatch):
    monkeypatch.setattr(pf, "BUDGET", 3)
    p, _ = make(world)
    states = [p.request("discover", dict(REF, project_id=f"P{n}"))["state"] for n in range(5)]
    settle(p)
    assert states[:3] == ["queued"] * 3 and states[3:] == ["skipped"] * 2 and p.stats["skipped"] == 2


def test_disabled_by_setting_or_lite_mode_and_while_rate_limited(world):
    publish_alpha(world)
    p, cfg = make(world, {"prefetch": False})
    assert p.request("discover", REF) == {"state": "skipped", "reason": "off"}
    cfg.update(prefetch=True, lite=True)
    assert p.request("discover", REF)["reason"] == "lite"
    cfg.update(lite=False)
    world.content.clients["modrinth"].http._pause_until = time.monotonic() + 30
    assert p.request("discover", REF)["reason"] == "backoff"
    assert hits(world) == 0


@pytest.mark.parametrize("kind,ref", [
    ("download", {"id": "x"}), ("discover", {"source": "evil", "project_id": "A", "kind": "mod"}),
    ("discover", {"source": "modrinth", "project_id": "../x", "kind": "mod"}),
    ("discover", {"source": "modrinth", "project_id": "A", "kind": "exe"}),
    ("discover", {"source": "modrinth", "project_id": "A", "kind": "mod", "loader": "a/b"}),
    ("instance", {"id": "../../etc"}), ("instance", {}), ("instance", "nope"),
])
def test_bad_requests_are_refused(world, kind, ref):
    p, _ = make(world)
    with pytest.raises(ValidationError):
        p.request(kind, ref)
    assert world.server.seen == []


def test_unlisted_hosts_are_never_called(world):
    publish_alpha(world)
    p, _ = make(world)
    p._host_ok = lambda url: False
    p.request("discover", REF)
    settle(p)
    assert hits(world) == 0


def test_instance_prefetch_warms_the_update_lookup(world):
    publish_alpha(world)
    run_install(world, version_id="a1")
    before = hits(world)
    p, _ = make(world)
    p._clean("instance", {"id": world.instance["id"]})
    p.request("instance", {"id": world.instance["id"]})
    settle(p)
    mid = hits(world)
    p.updates.check(world.instance["id"])
    assert hits(world) == mid, "opening the instance page should reuse what the hover fetched"
    assert mid >= before


def test_etag_revalidation_sends_if_none_match_and_keeps_the_cached_body(world):
    publish_alpha(world)
    world.server.etags["/v2/project/AAA/version"] = '"abc"'
    modrinth = Modrinth(ApiCache(world.paths.db_file.with_name("etag.sqlite")), world.server.base + "/v2")
    modrinth.http.get("project/AAA/version", {"loaders": ""}, ttl=0.05)
    time.sleep(0.1)                                      # the cached copy is now stale
    data, stale = modrinth.http.get("project/AAA/version", {"loaders": ""}, ttl=0.05)
    sent = [h for path, h in world.server.seen if path.startswith("/v2/project/AAA/version")]
    assert len(sent) == 2 and sent[1].get("if-none-match") == '"abc"' and not stale and data
    modrinth.http.get("project/AAA/version", {"loaders": ""}, ttl=60)      # fresh again after the 304: no request
    assert len([1 for path, _ in world.server.seen if path.startswith("/v2/project/AAA/version")]) == 2


def test_old_api_cache_databases_get_the_etag_column(tmp_path):
    import sqlite3
    db = tmp_path / "old.sqlite"
    con = sqlite3.connect(db)
    con.execute("CREATE TABLE api_cache (key TEXT PRIMARY KEY, body TEXT NOT NULL, fetched REAL NOT NULL)")
    con.execute("INSERT INTO api_cache VALUES ('k', '{\"a\": 1}', ?)", (time.time(),))
    con.commit()
    con.close()
    cache = ApiCache(db)
    assert cache.get("k", 60) == ({"a": 1}, True)
    cache.put("k", {"a": 2}, '"e"')
    assert cache.etag("k") == '"e"'
