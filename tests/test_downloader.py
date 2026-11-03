import hashlib
import threading
import time

import pytest

from vortexmc.core.aioloop import BackgroundLoop
from vortexmc.core.errors import FileSystemError, NetworkError, TaskCancelled
from vortexmc.core.events import EventBus
from vortexmc.core.tasks import Task
from vortexmc.services import downloader as dl_mod
from vortexmc.services.downloader import Downloader, Item, is_valid

BODY = bytes(range(256)) * 4000  # about 1 MB


@pytest.fixture(autouse=True)
def fast_backoff(monkeypatch):
    monkeypatch.setattr(dl_mod, "BACKOFF", 0.01)


@pytest.fixture
def dl():
    return Downloader(BackgroundLoop(), lambda: 4)


def sha1(b):
    return hashlib.sha1(b).hexdigest()


def item(server, tmp_path, body=BODY, path="/f.bin", **kw):
    server.files[path] = body
    args = {"size": len(body), "sha1": sha1(body), **kw}
    return Item(server.base + path, tmp_path / "out" / path.strip("/"), **args)


def test_downloads_in_parallel_and_skips_valid(dl, server, tmp_path):
    items = [item(server, tmp_path, BODY[:1000 + i], f"/f{i}.bin") for i in range(20)]
    assert dl.run(items) == 20
    assert all(is_valid(i, True) for i in items)
    assert dl.run(items) == 0
    assert not list((tmp_path / "out").glob("*.part"))


def test_sha256_is_checked(dl, server, tmp_path):
    good = item(server, tmp_path, sha1=None, sha256=hashlib.sha256(BODY).hexdigest())
    assert dl.run([good]) == 1
    bad = Item(good.url, tmp_path / "bad.bin", len(BODY), sha256="0" * 64)
    with pytest.raises(NetworkError, match="checksum"):
        dl.run([bad])


def test_retries_server_errors(dl, server, tmp_path):
    i = item(server, tmp_path)
    server.faults["/f.bin"] = [500, 503]
    assert dl.run([i]) == 1 and is_valid(i, True)
    assert server.hits["/f.bin"] == 3


def test_resumes_after_cut_connection(dl, server, tmp_path):
    i = item(server, tmp_path)
    server.faults["/f.bin"] = ["cut"]
    assert dl.run([i]) == 1 and is_valid(i, True)
    assert len(server.ranges) == 1 and server.ranges[0] != "bytes=0-"


def test_resumes_part_left_by_earlier_run(dl, server, tmp_path):
    i = item(server, tmp_path)
    i.dest.parent.mkdir(parents=True)
    i.dest.with_name("f.bin.part").write_bytes(BODY[:5000])
    dl.run([i])
    assert server.ranges == ["bytes=5000-"] and is_valid(i, True)


def test_server_ignoring_range_restarts_cleanly(dl, server, tmp_path):
    i = item(server, tmp_path)
    i.dest.parent.mkdir(parents=True)
    i.dest.with_name("f.bin.part").write_bytes(BODY[:5000])
    server.faults["/f.bin"] = ["norange"]
    dl.run([i])
    assert is_valid(i, True)


def test_corrupt_part_is_discarded(dl, server, tmp_path):
    i = item(server, tmp_path)
    i.dest.parent.mkdir(parents=True)
    i.dest.with_name("f.bin.part").write_bytes(b"x" * 5000)
    dl.run([i])
    assert is_valid(i, True)


def test_part_larger_than_file_is_discarded(dl, server, tmp_path):
    i = item(server, tmp_path, b"abc")
    i.dest.parent.mkdir(parents=True)
    i.dest.with_name("f.bin.part").write_bytes(b"x" * 5000)
    dl.run([i])
    assert i.dest.read_bytes() == b"abc"


def test_404_fails_fast_with_readable_error(dl, server, tmp_path):
    i = Item(server.base + "/missing.bin", tmp_path / "missing.bin", 10, "0" * 40)
    with pytest.raises(NetworkError, match="missing.bin: server replied 404"):
        dl.run([i])
    assert server.hits["/missing.bin"] == 1


def test_unreachable_host_is_a_network_error(dl, tmp_path):
    i = Item("http://127.0.0.1:9/x.bin", tmp_path / "x.bin", 10)
    with pytest.raises(NetworkError, match="Could not download x.bin"):
        dl.run([i])


def test_target_folder_is_a_file_gives_fs_error(dl, server, tmp_path):
    (tmp_path / "out").write_text("in the way")
    with pytest.raises(FileSystemError):
        dl.run([item(server, tmp_path)])


def test_cancel_stops_the_run(dl, server, tmp_path, monkeypatch):
    task = Task("t", EventBus())
    i = item(server, tmp_path)
    server.faults["/f.bin"] = [500] * 3
    monkeypatch.setattr(dl_mod, "BACKOFF", 5)
    threading.Timer(0.2, task._cancel.set).start()
    t0 = time.time()
    with pytest.raises(TaskCancelled):
        dl.run([i], task)
    assert time.time() - t0 < 3


def test_progress_reaches_task_with_speed(dl, server, tmp_path):
    task = Task("t", EventBus())
    dl.run([item(server, tmp_path)], task, label="Game files", span=(0.2, 0.4))
    assert 0.2 <= (task.progress or 0) <= 0.4
    assert task.message.startswith("Game files")


def test_second_run_waits_for_first(dl, server, tmp_path):
    a, b = item(server, tmp_path), item(server, tmp_path)  # same target
    out = []
    threads = [threading.Thread(target=lambda x=x: out.append(dl.run([x]))) for x in (a, b)]
    [t.start() for t in threads]
    [t.join(10) for t in threads]
    assert sorted(out) == [0, 1] and is_valid(a, True)
