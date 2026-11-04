"""Shared fixtures and builders for the content tests: a fake Modrinth/CurseForge on the local test server."""
import hashlib
import json

import pytest

from vortexmc.core.errors import NotConfiguredError
from vortexmc.core.events import EventBus
from vortexmc.core.aioloop import BackgroundLoop
from vortexmc.core.paths import Paths
from vortexmc.core.tasks import Task
from vortexmc.services.apicache import ApiCache
from vortexmc.services.content import Content
from vortexmc.services.curseforge import CurseForge
from vortexmc.services.downloader import Downloader
from vortexmc.services.instances import Instances
from vortexmc.services.modrinth import Modrinth

JAR = b"PK\x03\x04 pretend jar " * 500
LIB = b"PK\x03\x04 pretend lib " * 300


def sha1(b):
    return hashlib.sha1(b).hexdigest()


def j(obj):
    return json.dumps(obj).encode()


def mver(vid, pid, number, channel="release", date="2026-01-01T00:00:00Z", deps=(), loaders=("fabric",), mc=("1.21.1",),
         filename=None, body=JAR, host=""):
    name = filename or f"{pid}-{number}.jar"
    return {"id": vid, "project_id": pid, "name": f"Build {number}", "version_number": number, "version_type": channel,
            "date_published": date, "game_versions": list(mc), "loaders": list(loaders),
            "dependencies": [{"project_id": d[0], "version_id": d[1] if len(d) > 1 else None, "dependency_type": d[2] if len(d) > 2 else "required"} for d in deps],
            "files": [{"hashes": {"sha1": sha1(body), "sha512": "x"}, "url": f"{host}/cdn/{name}", "filename": name,
                       "primary": True, "size": len(body)}]}


@pytest.fixture
def world(tmp_path, server):
    paths = Paths(tmp_path / "home")
    paths.ensure()
    instances = Instances(paths.instances_dir)
    instance = instances.create("Test", "1.21.1", loader="fabric", loader_version="0.16.9")
    cache = ApiCache(paths.db_file)
    cf_key = {"value": "secret-key"}
    cf = CurseForge(cache, lambda: cf_key["value"] or (_ for _ in ()).throw(NotConfiguredError("no key")), server.base + "/v1")
    active = set()
    content = Content(paths, Downloader(BackgroundLoop(), lambda: 4), instances, lambda i: i in active,
                      lambda: cf_key["value"], modrinth=Modrinth(cache, server.base + "/v2"), curseforge=cf,
                      host_ok=lambda url: True)
    server.files["/v2/projects"] = j([{"id": "AAA", "title": "Alpha"}, {"id": "BBB", "title": "Beta Lib"}])
    server.files["/cdn/AAA-2.0.jar"] = JAR
    server.files["/cdn/BBB-1.0.jar"] = LIB
    return type("W", (), {"paths": paths, "instances": instances, "instance": instance, "content": content, "server": server,
                          "cf_key": cf_key, "active": active, "cache": cache})


def publish_alpha(w, deps=(("BBB",),)):
    h = w.server.base
    w.server.files["/v2/project/AAA/version"] = j([
        mver("a1", "AAA", "1.0", date="2026-01-01T00:00:00Z", host=h),
        mver("a2", "AAA", "2.0", date="2026-03-01T00:00:00Z", deps=deps, host=h),
        mver("a3", "AAA", "3.0-beta", "beta", "2026-05-01T00:00:00Z", host=h)])
    w.server.files["/v2/project/BBB/version"] = j([mver("b1", "BBB", "1.0", body=LIB, host=h)])


def run_install(w, source="modrinth", pid="AAA", kind="mod", version_id="", world="", force=False, instance=None):
    task = Task("t", EventBus())
    return w.content.install((instance or w.instance)["id"], source, pid, kind, version_id, world, force, task)


def modrinth_hit(pid="AAA", slug="alpha"):
    return {"project_id": pid, "slug": slug, "title": "Alpha", "description": "d", "author": "me", "icon_url": "",
            "downloads": 5, "display_categories": ["optimization"], "versions": ["1.21.1"], "categories": ["fabric", "quilt"],
            "date_modified": "2026-01-01T00:00:00Z"}


def cf_mod(mid=7, slug="alpha", indexes=((  "1.21.1", 4),)):
    return {"id": mid, "name": "Alpha CF", "slug": slug, "summary": "s", "downloadCount": 9, "authors": [{"name": "you"}],
            "logo": {"thumbnailUrl": "https://media.forgecdn.net/x.png"}, "links": {"websiteUrl": "https://www.curseforge.com/minecraft/mc-mods/alpha"},
            "latestFilesIndexes": [{"gameVersion": v, "modLoader": m, "fileId": 1} for v, m in indexes], "allowModDistribution": True}


def search(w, **kw):
    args = dict(query="", kind="mod", sources=["modrinth", "curseforge"], mc="1.21.1", loader="fabric", category="", sort="relevance",
                page=0, show_incompatible=False)
    return w.content.search(**{**args, **kw})


def cf_file(fid, mid, name, rel=1, date="2026-02-01T00:00:00Z", url="auto", deps=(), games=("1.21.1", "Fabric"), body=JAR, host=""):
    return {"id": fid, "modId": mid, "displayName": name, "fileName": f"{name}.jar", "releaseType": rel, "fileDate": date,
            "fileLength": len(body), "downloadUrl": f"{host}/cdn/{name}.jar" if url == "auto" else url, "isAvailable": True,
            "gameVersions": list(games), "hashes": [{"value": sha1(body), "algo": 1}, {"value": "md5", "algo": 2}],
            "dependencies": [{"modId": d, "relationType": r} for d, r in deps]}
