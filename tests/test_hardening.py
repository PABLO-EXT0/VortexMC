"""M19: the guarantees a release leans on, each tested at the level a bug would actually show up."""
import hashlib
import io
import json
import os
import sqlite3
import tarfile
import threading
import zipfile

import pytest

from vortexmc.core.aioloop import BackgroundLoop
from vortexmc.core.config import ConfigStore
from vortexmc.core.errors import NetworkError, ValidationError
from vortexmc.core import fsutil, security
from vortexmc.services import download_hosts, net
from vortexmc.services.apicache import ApiCache
from vortexmc.services.download_queue import DownloadQueue
from vortexmc.services.downloader import Downloader, Item
from vortexmc.services.health_cache import HealthCache
from vortexmc.services.instances import Instances

BODY = b"verified bytes"


def make_downloader(tmp_path, parallel=2):
    return Downloader(BackgroundLoop(), lambda: parallel, staging=tmp_path / "staging")


# --- hosts and redirects ---------------------------------------------------------------------------------------
@pytest.mark.parametrize("url", ["https://cdn.modrinth.com/a.jar", "https://piston-data.mojang.com/x", "https://github.com/a/b",
                                 "https://edge.forgecdn.net/f.jar", "https://maven.fabricmc.net/x.jar", "https://repo1.maven.org/x.jar"])
def test_trusted_sites_pass(url):
    assert download_hosts.url_allowed(url)


@pytest.mark.parametrize("url", ["https://cdn.modrinth.com.evil.io/a.jar", "https://evilmodrinth.com/a", "ftp://github.com/x",
                                 "https://user@evil.io/github.com", "https://127.0.0.1/x", "", None, 5])
def test_everything_else_is_refused(url, monkeypatch):
    monkeypatch.setattr(download_hosts, "ALLOW_LOOPBACK_FOR_TESTS", False)
    with pytest.raises(NetworkError):
        download_hosts.trusted_url(url)


def test_plain_http_to_a_trusted_site_moves_to_https(monkeypatch):
    monkeypatch.setattr(download_hosts, "ALLOW_LOOPBACK_FOR_TESTS", False)
    assert download_hosts.trusted_url("http://files.minecraftforge.net/maven/x.jar") == "https://files.minecraftforge.net/maven/x.jar"
    with pytest.raises(NetworkError):
        download_hosts.trusted_url("http://evil.io/x.jar")


def test_loopback_exception_cannot_be_turned_on_from_outside(monkeypatch):
    monkeypatch.setattr(download_hosts, "ALLOW_LOOPBACK_FOR_TESTS", False)
    monkeypatch.setenv("ALLOW_LOOPBACK_FOR_TESTS", "1")
    assert not download_hosts.url_allowed("http://127.0.0.1:1/x")


def test_a_download_redirected_off_the_list_stops_and_leaves_nothing(tmp_path, server):
    server.redirects["/start"] = "https://evil.example/payload.jar"
    dest = tmp_path / "out" / "a.jar"
    with pytest.raises(NetworkError, match="trusted"):
        make_downloader(tmp_path).run([Item(server.base + "/start", dest, sha1=hashlib.sha1(BODY).hexdigest())])
    assert not dest.exists()


def test_a_redirect_inside_the_list_is_followed_and_hash_checked(tmp_path, server):
    server.files["/final"] = BODY
    server.redirects["/start"] = "/final"
    dest = tmp_path / "a.jar"
    make_downloader(tmp_path).run([Item(server.base + "/start", dest, sha1=hashlib.sha1(BODY).hexdigest())])
    assert dest.read_bytes() == BODY


def test_small_fetches_check_redirects_too(server):
    server.redirects["/start"] = "https://evil.example/x"
    with pytest.raises(NetworkError, match="trusted"):
        net.fetch_bytes(server.base + "/start")


def test_small_fetches_are_size_capped(server):
    server.files["/big"] = b"x" * 2048
    with pytest.raises(NetworkError, match="more data"):
        net.fetch_bytes(server.base + "/big", limit=1024)


# --- hash verification ------------------------------------------------------------------------------------------
def test_a_wrong_hash_never_reaches_the_destination_or_stays_in_staging(tmp_path, server, monkeypatch):
    monkeypatch.setattr("vortexmc.services.downloader.BACKOFF", 0)
    server.files["/f"] = BODY
    dest = tmp_path / "a.jar"
    dl = make_downloader(tmp_path)
    with pytest.raises(NetworkError, match="checksum"):
        dl.run([Item(server.base + "/f", dest, sha256="0" * 64)])
    assert not dest.exists() and not list((tmp_path / "staging").glob("*"))


def test_an_uppercase_published_hash_is_accepted(tmp_path, server):
    server.files["/f"] = BODY
    dest = tmp_path / "a.jar"
    make_downloader(tmp_path).run([Item(server.base + "/f", dest, sha1=hashlib.sha1(BODY).hexdigest().upper())])
    assert dest.read_bytes() == BODY


# --- archives ---------------------------------------------------------------------------------------------------
def tar_with(tmp_path, build):
    path = tmp_path / "a.tar.gz"
    with tarfile.open(path, "w:gz") as t:
        build(t)
    (tmp_path / "out").mkdir()
    return path, tmp_path / "out"


def add_file(t, name, data=b"x"):
    info = tarfile.TarInfo(name)
    info.size = len(data)
    t.addfile(info, io.BytesIO(data))


def add_link(t, name, target, kind=tarfile.SYMTYPE):
    info = tarfile.TarInfo(name)
    info.type, info.linkname = kind, target
    t.addfile(info)


def test_tar_with_normal_files_and_inner_links_unpacks(tmp_path):
    def build(t):
        add_file(t, "jdk/bin/java", b"run")
        add_link(t, "jdk/bin/java2", "java")
    path, out = tar_with(tmp_path, build)
    security.safe_extract(path, out)
    assert (out / "jdk/bin/java").read_bytes() == b"run"


@pytest.mark.parametrize("build", [
    lambda t: add_file(t, "../evil"),
    lambda t: add_link(t, "link", "/etc/passwd"),
    lambda t: add_link(t, "a/link", "../../evil"),
    lambda t: add_link(t, "hard", "../evil", tarfile.LNKTYPE),
    lambda t: add_link(t, "dev", "", tarfile.CHRTYPE),
], ids=["traversal", "absolute-link", "escaping-link", "escaping-hardlink", "device"])
def test_tar_tricks_are_refused_before_anything_is_written(tmp_path, build):
    path, out = tar_with(tmp_path, build)
    with pytest.raises(ValidationError):
        security.safe_extract(path, out)
    assert not list(out.iterdir())


def test_a_tar_that_is_too_big_is_refused(tmp_path, monkeypatch):
    monkeypatch.setattr(security, "MAX_RUNTIME_BYTES", 4)
    path, out = tar_with(tmp_path, lambda t: add_file(t, "big", b"12345"))
    with pytest.raises(ValidationError, match="too much"):
        security.safe_extract(path, out)


def zip_with(tmp_path, entries):
    path = tmp_path / "a.zip"
    with zipfile.ZipFile(path, "w", zipfile.ZIP_DEFLATED) as z:
        for name, data in entries:
            z.writestr(name, data)
    (tmp_path / "out").mkdir()
    return path, tmp_path / "out"


@pytest.mark.parametrize("name", ["../evil", "/abs", "C:/x", "a/../../evil", "con.txt", "a\\..\\..\\evil"])
def test_zip_slip_is_refused(tmp_path, name):
    path, out = zip_with(tmp_path, [(name, "x")])
    with pytest.raises(ValidationError):
        security.safe_extract(path, out)


def test_zip_bomb_is_refused(tmp_path):
    path, out = zip_with(tmp_path, [("bomb", b"\0" * (8 * 1024 * 1024))])
    with zipfile.ZipFile(path) as z, pytest.raises(ValidationError, match="suspiciously"):
        security.check_zip(z, max_ratio=100)


def test_zip_with_a_link_is_refused(tmp_path):
    path = tmp_path / "l.zip"
    with zipfile.ZipFile(path, "w") as z:
        info = zipfile.ZipInfo("link")
        info.external_attr = 0o120777 << 16
        z.writestr(info, "/etc/passwd")
    (tmp_path / "out").mkdir()
    with pytest.raises(ValidationError, match="link"):
        security.safe_extract(path, tmp_path / "out")


# --- paths ------------------------------------------------------------------------------------------------------
@pytest.mark.parametrize("rel", ["../x", "a/../../x", "/etc/passwd", "C:\\x", "..\\x", ""])
def test_inside_refuses_traversal(tmp_path, rel):
    with pytest.raises(ValidationError):
        fsutil.inside(tmp_path, rel)


@pytest.mark.skipif(os.name == "nt", reason="links need privileges on Windows")
def test_inside_and_safe_join_refuse_a_link_out_of_the_folder(tmp_path):
    root, away = tmp_path / "root", tmp_path / "away"
    root.mkdir(), away.mkdir()
    (root / "mods").symlink_to(away)
    for join in (fsutil.inside, security.safe_join):
        with pytest.raises(ValidationError):
            join(root, "mods/a.jar")


def test_id_checks_do_not_accept_a_trailing_newline():
    from vortexmc.services.instances import ID
    assert ID.match("abc") and not ID.match("abc\n")


# --- atomic writes and recovery ---------------------------------------------------------------------------------
def test_a_failed_write_keeps_the_old_file_and_leaves_no_temp(tmp_path, monkeypatch):
    path = tmp_path / "a.json"
    fsutil.write_json(path, {"v": 1})
    monkeypatch.setattr(fsutil.os, "fsync", lambda _fd: (_ for _ in ()).throw(OSError("disk full")))
    with pytest.raises(Exception, match="disk full"):
        fsutil.write_json(path, {"v": 2})
    assert fsutil.read_json(path) == {"v": 1} and [p.name for p in tmp_path.iterdir()] == ["a.json"]


def test_concurrent_writers_never_leave_a_mixed_file(tmp_path):
    path = tmp_path / "a.json"

    def writer(n):
        for _ in range(40):
            fsutil.write_json(path, {"n": n, "pad": "x" * 4000})
    threads = [threading.Thread(target=writer, args=(i,)) for i in range(6)]
    [t.start() for t in threads]
    [t.join() for t in threads]
    assert fsutil.read_json(path)["pad"] == "x" * 4000 and not list(tmp_path.glob("*.tmp"))


def test_private_files_are_private_from_the_first_byte(tmp_path):
    if os.name == "nt":
        pytest.skip("POSIX modes")
    path = tmp_path / "s"
    fsutil.write_private(path, b"x")
    assert path.stat().st_mode & 0o777 == 0o600


def test_config_comes_back_from_its_last_good_copy(tmp_path):
    store = ConfigStore(tmp_path / "config.json")
    store.load()
    store.update({"ui": {"density": "compact"}})
    store.update({"ui": {"radius": 4}})
    (tmp_path / "config.json").write_text("{ broken", encoding="utf-8")
    again = ConfigStore(tmp_path / "config.json")
    again.load()
    assert again.get()["ui"]["density"] == "compact" and any("restored" in w for w in again.warnings)
    assert list(tmp_path.glob("config.json.bad-*"))


def test_config_without_a_copy_falls_back_to_defaults(tmp_path):
    (tmp_path / "config.json").write_bytes(b"\xff\xfe not json")
    store = ConfigStore(tmp_path / "config.json")
    store.load()
    assert store.get()["ui"]["theme"] == "dark"


def test_a_damaged_save_does_not_replace_the_good_backup(tmp_path):
    path = tmp_path / "a.json"
    fsutil.write_json(path, {"good": 1}, backup=True)
    fsutil.write_json(path, {"good": 2}, backup=True)
    path.write_text("broken", encoding="utf-8")
    fsutil.write_json(path, {"good": 3}, backup=True)
    assert fsutil.read_json(tmp_path / "a.json.bak") == {"good": 1}


def test_a_damaged_instance_comes_back(tmp_path):
    instances = Instances(tmp_path)
    data = instances.create("World", "1.21")
    instances.update(data["id"], {"memory_mb": 2048})
    file = tmp_path / data["id"] / "instance.json"
    file.write_text("{", encoding="utf-8")
    assert instances.get(data["id"])["id"] == data["id"]
    assert json.loads(file.read_text(encoding="utf-8"))["id"] == data["id"]


def test_odd_values_in_instance_files_do_not_break_the_list(tmp_path):
    instances = Instances(tmp_path)
    a = instances.create("A", "1.21")
    file = tmp_path / a["id"] / "instance.json"
    file.write_text(json.dumps({**a, "last_played": "soon", "name": 5}), encoding="utf-8")
    instances.create("B", "1.21")
    assert len(instances.list()[0]) == 2


GARBAGE = b"this is not a database" * 400


def test_a_damaged_health_cache_never_stops_the_launcher(tmp_path):
    db = tmp_path / "health.db"
    db.write_bytes(GARBAGE)
    cache = HealthCache(db)
    cache.put_many("mod_meta", {"k": {"v": 1}})
    assert cache.get_many("mod_meta", ["k"]) == {"k": {"v": 1}} and list(tmp_path.glob("health.db.bad-*"))


def test_a_damaged_api_cache_is_rebuilt(tmp_path):
    db = tmp_path / "api.sqlite"
    db.write_bytes(GARBAGE)
    cache = ApiCache(db)
    cache.put("k", {"a": 1})
    assert cache.get("k", 60) == ({"a": 1}, True)


def test_a_damaged_download_queue_is_rebuilt(tmp_path):
    db = tmp_path / "downloads.sqlite"
    db.write_bytes(GARBAGE)
    queue = DownloadQueue(db, tmp_path)
    queue.track([Item("https://cdn.modrinth.com/a", tmp_path / "shared" / "a", 1, "0" * 40)], "test")
    assert len(queue.rows()) == 1
    assert sqlite3.connect(db).execute("SELECT COUNT(*) FROM downloads").fetchone() == (1,)
