"""Persistent download queue: survives restarts, resumes with Range + If-Range, distrusts its own database."""
import hashlib
import sqlite3
import threading
import time

import pytest

from vortexmc.core.aioloop import BackgroundLoop
from vortexmc.core.audit import AuditLog
from vortexmc.core.errors import NetworkError, TaskCancelled, ValidationError
from vortexmc.core.events import EventBus
from vortexmc.core.paths import Paths
from vortexmc.core.tasks import Task, TaskManager
from vortexmc.services import downloader as dl_mod
from vortexmc.services.download_center import DownloadCenter
from vortexmc.services.download_queue import DownloadQueue
from vortexmc.services.downloader import Downloader, Item, is_valid

BODY = bytes(range(256)) * 4000


@pytest.fixture(autouse=True)
def fast(monkeypatch):
    monkeypatch.setattr(dl_mod, "BACKOFF", 0.01)
    monkeypatch.setattr(dl_mod, "SAVE_EVERY", 0.0)


class Proc:
    """One 'run' of the launcher over the same data folder. Make a second one to simulate a restart."""

    def __init__(self, tmp_path, server, host_ok=None, resume="ask"):
        self.paths = Paths(tmp_path / "home")
        self.paths.ensure()
        self.audit = AuditLog(self.paths.audit_file)
        ok = host_ok or (lambda url: str(url).startswith(server.base))
        self.queue = DownloadQueue(self.paths.downloads_db, self.paths.root, self.audit, ok)
        self.dl = Downloader(BackgroundLoop(), lambda: 4, queue=self.queue, staging=self.paths.staging_dir)
        self.bus = EventBus()
        self.events = []
        self.bus.subscribe(lambda n, d: self.events.append(d), "downloads")
        self.tasks = TaskManager(self.bus)
        self.center = DownloadCenter(self.queue, self.dl, self.tasks, self.bus, lambda: {"resume": resume}, self.audit)

    def item(self, server, rel="shared/libraries/a.bin", body=BODY, path="/a.bin", **kw):
        server.files[path] = body
        args = {"size": len(body), "sha1": hashlib.sha1(body).hexdigest(), **kw}
        return Item(server.base + path, self.paths.root / rel, **args)


def wait(task, timeout=15):
    end = time.time() + timeout
    while not task.finished and time.time() < end:
        time.sleep(0.02)
    assert task.finished, "task did not finish"
    return task


def leave_partial(proc, item, upto=5000, etag='"v1"'):
    """What a crash leaves behind: a queue row marked active and a staged partial file."""
    proc.queue.track([item], "Launching test")
    proc.queue.progress(item.dest, upto, etag)
    part = proc.dl.part_path(item)
    part.parent.mkdir(parents=True, exist_ok=True)
    part.write_bytes(BODY[:upto])


def test_downloads_are_staged_and_leave_nothing_behind(tmp_path, server):
    p = Proc(tmp_path, server)
    item = p.item(server)
    assert p.dl.run([item]) == 1 and is_valid(item, True)
    assert not list(p.paths.staging_dir.glob("*.part")) and not list(item.dest.parent.glob("*.part"))
    assert p.queue.rows() == []


def test_restart_resumes_from_the_partial_file_with_if_range(tmp_path, server):
    first = Proc(tmp_path, server)
    item = first.item(server)
    server.etags["/a.bin"] = '"v1"'
    leave_partial(first, item)
    second = Proc(tmp_path, server)                     # the launcher was restarted
    info = second.center.startup(delay=999)
    assert info["interrupted"] == 1 and info["resumable"] == 1 and second.events[-1]["resumable"] == 1
    task = wait(second.center.resume() and second.tasks.get(second.tasks.list()[0]["id"]))
    assert task.state == "done" and is_valid(item, True)
    assert server.ranges == ["bytes=5000-"] and server.seen[-1][1].get("if-range") == '"v1"'
    assert second.queue.rows() == [] and not list(second.paths.staging_dir.glob("*.part"))


def test_a_changed_file_on_the_server_restarts_instead_of_corrupting(tmp_path, server):
    first = Proc(tmp_path, server)
    item = first.item(server)
    server.etags["/a.bin"] = '"v2"'                    # changed since the partial copy was made
    leave_partial(first, item, etag='"v1"')
    second = Proc(tmp_path, server)
    second.center.startup(delay=999)
    wait(second.tasks.get(second.center.resume()["id"]))
    assert is_valid(item, True) and server.ranges == []     # a whole new answer, no range used


def test_auto_policy_resumes_by_itself_and_off_never_does(tmp_path, server):
    first = Proc(tmp_path, server)
    item = first.item(server)
    leave_partial(first, item)
    off = Proc(tmp_path, server, resume="off")
    off.center.startup(delay=0)
    time.sleep(0.2)
    assert off.tasks.list() == [] and not item.dest.exists()
    auto = Proc(tmp_path, server, resume="auto")
    auto.center.startup(delay=0)
    deadline = time.time() + 10
    while not (auto.tasks.list() and auto.tasks.list()[0]["finished"]) and time.time() < deadline:
        time.sleep(0.05)
    assert is_valid(item, True)


def test_a_part_with_wrong_bytes_is_caught_by_the_hash(tmp_path, server):
    first = Proc(tmp_path, server)
    item = first.item(server)
    leave_partial(first, item)
    first.dl.part_path(item).write_bytes(b"\x01" * 5000)        # corrupted on disk
    second = Proc(tmp_path, server)
    second.center.startup(delay=999)
    wait(second.tasks.get(second.center.resume()["id"]))
    assert is_valid(item, True)                                  # restarted clean, final hash verified


def test_hash_mismatch_deletes_and_never_installs(tmp_path, server):
    p = Proc(tmp_path, server)
    item = p.item(server)
    bad = Item(item.url, item.dest, item.size, "0" * 40)
    with pytest.raises(NetworkError, match="checksum"):
        p.dl.run([bad])
    assert not item.dest.exists() and not list(p.paths.staging_dir.glob("*.part"))


def test_pause_keeps_progress_and_cancel_forgets_it(tmp_path, server):
    server.latency = 0.4
    p = Proc(tmp_path, server)
    a, b = p.item(server, "shared/a.bin", path="/a.bin"), p.item(server, "shared/b.bin", BODY[:1000], "/b.bin")

    def run_with(mode):
        task = Task("Installing X", p.bus)
        threading.Timer(0.15, lambda: (setattr(task, "cancel_mode", mode), task._cancel.set())).start()
        with pytest.raises(TaskCancelled):
            p.dl.run([a, b], task)
    run_with("pause")
    states = {r["dest"]: r["state"] for r in p.queue.rows()}
    assert states == {"shared/a.bin": "paused", "shared/b.bin": "paused"}
    p.queue.forget()
    run_with("")                                      # a plain Cancel
    assert p.queue.rows() == [] and not list(p.paths.staging_dir.glob("*.part"))


def test_failures_are_listed_per_file_and_retry_works(tmp_path, server):
    p = Proc(tmp_path, server)
    item = p.item(server)
    server.faults["/a.bin"] = [404]
    with pytest.raises(NetworkError):
        p.dl.run([item])
    group = p.queue.groups()[0]
    assert group["state"] == "error" and group["errors"][0]["name"] == "a.bin" and "404" in group["errors"][0]["error"]
    wait(p.tasks.get(p.center.resume(group["group"])["id"]))
    assert is_valid(item, True) and p.queue.rows() == []


def test_dismiss_forgets_rows_and_deletes_partials(tmp_path, server):
    first = Proc(tmp_path, server)
    item = first.item(server)
    leave_partial(first, item)
    second = Proc(tmp_path, server)
    second.center.startup(delay=999)
    second.center.dismiss(second.queue.groups()[0]["group"])
    assert second.queue.rows() == [] and not list(second.paths.staging_dir.glob("*.part"))


def test_rows_that_cannot_finish_alone_stay_listed_but_do_not_resume(tmp_path, server):
    first = Proc(tmp_path, server)
    mod = first.item(server, "instances/abc/minecraft/mods/x.jar", path="/x.jar")
    nohash = Item(server.base + "/n.bin", first.paths.root / "shared/n.bin", 10)
    server.files["/n.bin"] = b"0123456789"
    first.queue.track([mod, nohash], "Install")
    second = Proc(tmp_path, server)
    second.center.startup(delay=999)
    view = second.center.view()
    assert view["resumable"] == 0 and view["groups"][0]["files"] == 2 and not view["groups"][0]["resumable"]
    assert second.center.resume() is None
    with pytest.raises(ValidationError, match="Start the install again"):
        second.center.resume(view["groups"][0]["group"])


# --- the database is not trusted ---
def tamper(proc, sql, args=()):
    con = sqlite3.connect(proc.paths.downloads_db)
    con.execute(sql, args)
    con.commit()
    con.close()


@pytest.mark.parametrize("column,value", [
    ("url", "https://evil.example.com/a.bin"),          # host not on the allowlist
    ("url", "http://cdn.modrinth.com/a.bin"),           # not https
    ("url", "file:///etc/passwd"),
    ("dest", "../../outside.bin"),                      # traversal
    ("dest", "/etc/cron.d/x"),                          # absolute
    ("dest", "shared/../../x"),
    ("dest", "C:/Windows/x.dll"),
    ("digest", "zz" * 20),                              # not hex
    ("digest", "ab" * 5),                               # wrong length for sha1
    ("size", -5),
    ("size", 10 ** 15),
    ("state", "exploding"),
])
def test_tampered_entries_are_dropped_and_audited(tmp_path, server, column, value):
    allowlist = lambda url: url.startswith("https://cdn.modrinth.com/")          # noqa: E731
    p = Proc(tmp_path, server, host_ok=allowlist)
    item = Item("https://cdn.modrinth.com/a.bin", p.paths.root / "shared/a.bin", 100, "a" * 40)
    p.queue.track([item], "Install")
    tamper(p, f"UPDATE downloads SET {column}=?", (value,))
    assert p.queue.rows() == [] and p.queue.resumable() == []
    assert any(e["action"] == "queue_reject" for e in p.audit.tail())
    assert not (p.paths.root.parent / "outside.bin").exists()


def test_default_allowlist_accepts_real_hosts_and_refuses_others():
    from vortexmc.services.download_hosts import url_allowed
    for good in ("https://piston-data.mojang.com/x", "https://libraries.minecraft.net/a", "https://cdn.modrinth.com/d/f.jar",
                 "https://edge.forgecdn.net/f", "https://objects.githubusercontent.com/x", "https://maven.fabricmc.net/a"):
        assert url_allowed(good), good
    for bad in ("http://piston-data.mojang.com/x", "https://mojang.com.evil.io/x", "https://evilmojang.com/x",
                "https://example.com/", "ftp://mojang.com/x", "", None, 5):
        assert not url_allowed(bad), bad


def test_nothing_secret_is_stored(tmp_path, server):
    p = Proc(tmp_path, server)
    item = p.item(server)
    p.queue.track([item], "Install")
    columns = [r[1] for r in sqlite3.connect(p.paths.downloads_db).execute("PRAGMA table_info(downloads)")]
    assert not {"headers", "token", "authorization", "cookie"} & set(columns)
    assert str(p.paths.root) not in " ".join(str(v) for row in sqlite3.connect(p.paths.downloads_db).execute("SELECT * FROM downloads") for v in row)


def test_old_staged_partials_are_swept(tmp_path, server):
    p = Proc(tmp_path, server)
    old, fresh = p.paths.staging_dir / "old.part", p.paths.staging_dir / "fresh.part"
    old.write_bytes(b"x")
    fresh.write_bytes(b"x")
    import os
    os.utime(old, (time.time() - 8 * 86400,) * 2)
    assert p.dl.sweep_staging() == 1 and not old.exists() and fresh.exists()
