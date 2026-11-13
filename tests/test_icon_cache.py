"""Project pictures: fetched by the launcher from the two content CDNs only, kept on disk, served from its own address."""
import urllib.error
import urllib.request

import httpx

from vortexmc.core.uiserver import UIServer
from vortexmc.core.paths import ui_dir
from vortexmc.services.icon_cache import IconCache

PNG = bytes.fromhex("89504e470d0a1a0a0000000d49484452000000010000000108060000001f15c4890000000d49444154789c6360000002000001e221bc330000000049454e44ae426082")
GOOD = "https://cdn.modrinth.com/data/P7dR8mSH/icon.png"


def cache(tmp_path, handler):
    seen = []

    def wrapped(request):
        seen.append(str(request.url))
        return handler(request)

    return IconCache(tmp_path, httpx.Client(transport=httpx.MockTransport(wrapped))), seen


def ok(request):
    return httpx.Response(200, headers={"content-type": "image/png"}, content=PNG)


def test_a_picture_is_fetched_once_and_kept(tmp_path):
    c, seen = cache(tmp_path, ok)
    path, kind = c.get(GOOD)
    assert kind == "image/png" and path.read_bytes() == PNG
    assert c.get(GOOD)[0] == path and len(seen) == 1      # the second ask is served from disk


def test_only_the_content_cdns_over_https_are_fetched(tmp_path):
    c, seen = cache(tmp_path, ok)
    for url in ("http://cdn.modrinth.com/a.png", "https://evil.example/a.png", "https://cdn.modrinth.com.evil.example/a.png", "https://user@cdn.modrinth.com/a.png", "file:///etc/passwd", "", None, 5):
        assert c.get(url) is None, url
    assert c.get("https://media.forgecdn.net/avatars/1/2/x.png") is not None and seen == ["https://media.forgecdn.net/avatars/1/2/x.png"]


def test_what_is_not_a_small_picture_is_refused(tmp_path):
    for response in (httpx.Response(200, headers={"content-type": "image/svg+xml"}, content=b"<svg/>"),
                     httpx.Response(200, headers={"content-type": "text/html"}, content=b"<html>"),
                     httpx.Response(200, headers={"content-type": "image/png"}, content=b"0" * (1024 ** 2 + 1)),
                     httpx.Response(302, headers={"location": "https://evil.example/x.png"}),
                     httpx.Response(404)):
        c, _ = cache(tmp_path, lambda r, response=response: response)
        assert c.get(GOOD) is None, response.status_code


def test_an_old_copy_serves_when_the_site_is_down(tmp_path):
    c, _ = cache(tmp_path, ok)
    path, _ = c.get(GOOD)
    import os
    os.utime(path, (1, 1))      # older than a week
    down, _ = cache(tmp_path, lambda r: (_ for _ in ()).throw(httpx.ConnectError("down")))
    assert down.get(GOOD)[0] == path


def test_the_ui_server_serves_icons_and_refuses_cross_site_asks(tmp_path):
    c, _ = cache(tmp_path, ok)
    server = UIServer(ui_dir(), icons=c.get)
    base = server.start()
    try:
        url = f"{base}/icon?u={GOOD}"
        with urllib.request.urlopen(url) as r:
            assert r.status == 200 and r.headers["Content-Type"] == "image/png" and r.read() == PNG
            assert "max-age" in r.headers["Cache-Control"]
        for bad in (f"{base}/icon?u=https://evil.example/a.png", f"{base}/icon"):
            try:
                urllib.request.urlopen(bad)
                raise AssertionError(bad)
            except urllib.error.HTTPError as e:
                assert e.code == 404
        req = urllib.request.Request(url, headers={"Sec-Fetch-Site": "cross-site"})
        try:
            urllib.request.urlopen(req)
            raise AssertionError("cross-site")
        except urllib.error.HTTPError as e:
            assert e.code == 403
    finally:
        server.stop()
