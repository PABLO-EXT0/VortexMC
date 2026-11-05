"""M19, second part: metadata, processes, shutdown, the local server, exports and start-up."""
import os
import signal
import subprocess
import sys
import time
import zipfile

import httpx
import pytest

from vortexmc.core.errors import NetworkError
from vortexmc.core.events import EventBus
from vortexmc.core import proc as procmod
from vortexmc.core.tasks import TaskManager
from vortexmc.core.uiserver import UIServer
from vortexmc.services import net
from vortexmc.services.gameproc import GameSession
from vortexmc.services.loader_meta import maven_versions

GARBAGE = b"this is not a database" * 400


# --- loader metadata --------------------------------------------------------------------------------------------
def test_xml_with_entities_is_refused():
    bomb = b'<?xml version="1.0"?><!DOCTYPE l [<!ENTITY a "aaaa">]><metadata><version>&a;</version></metadata>'
    with pytest.raises(NetworkError):
        maven_versions(bomb)


def test_plain_maven_metadata_still_reads():
    assert maven_versions(b"<metadata><versioning><versions><version>1.2.3</version></versions></versioning></metadata>") == ["1.2.3"]


def test_an_installer_with_no_published_checksum_is_never_run(server):
    from vortexmc.services.loader_install import _sidecar_sha1
    server.files["/i.jar.sha1"] = b"no hash here"
    with pytest.raises(NetworkError, match="checksum"):
        _sidecar_sha1(server.base + "/i.jar", "Forge")


# --- processes --------------------------------------------------------------------------------------------------
def test_children_never_inherit_our_keys():
    env = procmod.child_env({"PATH": "/bin", "VORTEX_CF_API_KEY": "k", "VORTEXMC_HOME": "/x", "vortex_ms_login": "1"})
    assert env == {"PATH": "/bin"}


@pytest.mark.skipif(os.name == "nt", reason="POSIX process groups")
def test_stopping_a_process_takes_its_children_with_it(tmp_path):
    pidfile = tmp_path / "pid"
    code = ("import subprocess,sys,time,pathlib\n"
            "c=subprocess.Popen([sys.executable,'-c','import time; time.sleep(60)'])\n"
            f"pathlib.Path({str(pidfile)!r}).write_text(str(c.pid))\ntime.sleep(60)\n")
    parent = subprocess.Popen([sys.executable, "-c", code], start_new_session=True)
    deadline = time.time() + 10
    while not (pidfile.exists() and pidfile.read_text()) and time.time() < deadline:
        time.sleep(0.05)
    child = int(pidfile.read_text())
    procmod.stop_tree(parent, 3.0)
    assert parent.returncode is not None
    deadline = time.time() + 5
    while time.time() < deadline:
        try:
            os.kill(child, 0)
        except ProcessLookupError:
            break
        with open(f"/proc/{child}/stat") as f:
            if f.read().rsplit(")", 1)[1].split()[0] == "Z":
                break
        time.sleep(0.05)
    else:
        os.kill(child, signal.SIGKILL)
        pytest.fail("the child outlived its parent")


def test_a_process_that_ignores_stop_is_forced(tmp_path):
    if os.name == "nt":
        pytest.skip("POSIX signals")
    code = "import signal,time\nsignal.signal(signal.SIGTERM, signal.SIG_IGN)\nprint('up',flush=True)\ntime.sleep(60)\n"
    p = subprocess.Popen([sys.executable, "-c", code], start_new_session=True, stdout=subprocess.PIPE)
    p.stdout.readline()
    procmod.stop_tree(p, 0.3)
    assert p.returncode == -signal.SIGKILL


def test_closing_the_launcher_stops_a_game_and_runs_its_exit_hooks(tmp_path):
    from vortexmc.services.launch import Launcher
    played = []
    bus = EventBus()
    launcher = Launcher(bus, TaskManager(bus), None, None, None, None)
    session = GameSession("one", bus, played.append)
    launcher._sessions["one"] = session
    session.attach([sys.executable, "-c", "import time; time.sleep(60)"], tmp_path)
    launcher.shutdown(timeout=8)
    assert session.state == "stopped" and len(played) == 1


def test_closing_keeps_downloads_resumable():
    bus = EventBus()
    tasks = TaskManager(bus)
    seen = []

    def work(task):
        while not task.cancelled:
            time.sleep(0.01)
        seen.append(task.cancel_mode)
        task.check_cancelled()
    tasks.start("Downloading", work)
    assert tasks.shutdown(timeout=3) == 0 and seen == ["pause"]


# --- local server -----------------------------------------------------------------------------------------------
def test_the_ui_server_only_answers_its_own_address(tmp_path):
    (tmp_path / "index.html").write_text("hi", encoding="utf-8")
    server = UIServer(tmp_path)
    base = server.start()
    try:
        with httpx.Client(trust_env=False) as client:
            assert client.get(f"{base}/index.html").status_code == 200
            assert client.get(f"{base}/index.html", headers={"Host": "evil.example"}).status_code == 403
    finally:
        server.stop()


# --- exports ----------------------------------------------------------------------------------------------------
def test_console_export_is_redacted(tmp_path):
    from vortexmc.services.launch import Launcher

    class Accounts:
        def list(self):
            return {"accounts": [{"name": "SteveTheGreat"}]}

    class Folders:
        def folder(self, _iid):
            return tmp_path
    bus = EventBus()
    launcher = Launcher(bus, TaskManager(bus), Folders(), Accounts(), None, None)
    session = GameSession("one", bus, lambda _s: None)
    session.note("Setting user: SteveTheGreat from /home/somebody/game with accessToken=abcdef123456")
    launcher._sessions["one"] = session
    text = open(launcher.export_console("one"), encoding="utf-8").read()
    assert "SteveTheGreat" not in text and "somebody" not in text and "abcdef123456" not in text


def test_files_from_before_1980_do_not_break_zips(tmp_path):
    old = tmp_path / "old.txt"
    old.write_text("x", encoding="utf-8")
    os.utime(old, (0, 0))
    with zipfile.ZipFile(tmp_path / "a.zip", "w", strict_timestamps=False) as z:
        z.write(old, "old.txt")
    assert zipfile.ZipFile(tmp_path / "a.zip").read("old.txt") == b"x"


def test_the_launcher_starts_with_a_damaged_health_cache(ctx):
    from vortexmc.api import Api
    (ctx.paths.root / "health.db").write_bytes(GARBAGE)
    assert Api(ctx).app_info()["ok"]


def test_a_failing_housekeeping_step_does_not_skip_safe_mode_recovery(ctx, monkeypatch):
    from vortexmc.services.game import GameServices
    game = GameServices(ctx)
    calls = []
    monkeypatch.setattr(game.trash, "enforce", lambda: (_ for _ in ()).throw(OSError("busy")))
    monkeypatch.setattr(game.safe_mode, "recover_all", lambda: calls.append("recovered"))
    game.maintain()
    assert calls == ["recovered"]


def test_old_leftovers_in_tmp_are_swept_and_new_work_is_not(ctx):
    from vortexmc.services.game import GameServices
    game = GameServices(ctx)
    old, fresh = ctx.paths.tmp_dir / "content-old", ctx.paths.tmp_dir / "content-new"
    old.mkdir(), fresh.mkdir()
    os.utime(old, (0, 0))
    game.sweep_tmp()
    assert not old.exists() and fresh.exists() and ctx.paths.staging_dir.exists()


def test_curseforge_files_are_never_bundled_into_an_export(tmp_path):
    from vortexmc.services.modpack_export import _bundled, _left_out
    c = {"other": [{"title": "cf", "blocked": True}, {"title": "own"}]}
    assert [o["title"] for o in _bundled(c, {"include_other": True})] == ["own"]
    assert [o["title"] for o in _left_out(c, {"include_other": True})] == ["cf"]


def test_the_user_agent_names_the_project_when_a_repo_is_set():
    assert net.USER_AGENT.startswith("VortexMC/")
    from vortexmc import release_info
    assert release_info.project_url() == (f"https://github.com/{release_info.UPDATE_REPO}" if release_info.UPDATE_REPO else "")
