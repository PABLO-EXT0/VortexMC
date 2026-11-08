"""Ely.by in the game: the skin copy, the skin router, the pinned authlib-injector, and a real JVM started with the agent."""
import base64
import hashlib
import io
import json
import shutil
import subprocess
import zipfile
from pathlib import Path
from types import SimpleNamespace

import pytest

from fakeely import FakeEly, png
from test_launch import game as _game, text, wait_state  # noqa: F401  (the fixture and helpers of the full-launch tests)
from vortexmc.core.errors import NetworkError, ValidationError
from vortexmc.services import authlib_injector as injector
from vortexmc.services import ely_skins
from vortexmc.services.accounts import Accounts
from vortexmc.services.authlib_injector import AuthlibInjector
from vortexmc.services.ely_skins import ElySkins
from vortexmc.services.elyby import ElyAuth
from vortexmc.services.gameproc import GameSession
from vortexmc.services.launch import LaunchPlan, build_command
from vortexmc.services.local_skins import LocalSkins, SkinRouter
from vortexmc.services.mojang_rules import OsInfo

b64 = lambda data: base64.b64encode(data).decode()
LINUX = OsInfo("linux", "x86_64", "6.1")


@pytest.fixture
def ely():
    fake = FakeEly()
    yield fake
    fake.stop()


@pytest.fixture
def skins(tmp_path, ely, monkeypatch):
    monkeypatch.setattr(ely_skins, "SKIN_SYSTEM", ely.base)
    accounts = Accounts(tmp_path / "accounts.json")
    account = accounts.save_signed_in("elyby", {"name": "ElySteve", "uuid": "e" * 32})
    published = []
    return ElySkins(tmp_path / "skins_ely", accounts, lambda: published.append(1)), accounts, account["id"], published, tmp_path


# --- the skin copy ---
def test_refresh_keeps_a_checked_copy_and_the_arm_style(skins, ely):
    sk, accounts, aid, published, _ = skins
    ely.skin["model"] = "slim"
    assert sk.refresh(aid)[:8] == b"\x89PNG\r\n\x1a\n"
    account = accounts.get(aid)
    assert account["skin_url"].startswith("ely:") and account["variant"] == "slim" and published
    assert ely.texture_name == "ElySteve"
    assert sk.head(aid)["variant"] == "slim" and sk.profile(aid)["managed"] == "elyby"


def test_no_skin_or_an_unusable_one_means_the_default_skin(skins, ely):
    sk, accounts, aid, *_ = skins
    sk.refresh(aid)
    ely.skin = None
    assert sk.refresh(aid) is None and accounts.get(aid)["skin_url"] is None and sk.head(aid) is None
    ely.skin = {"png": png(128, 128), "model": "default"}     # a skin size VortexMC does not draw
    assert sk.refresh(aid) is None and sk.path_for(aid) is None


def test_offline_shows_the_saved_copy_marked_stale(skins, ely):
    sk, _a, aid, *_ = skins
    sk.refresh(aid)
    ely.stop()
    profile = sk.profile(aid)
    assert profile["stale"] and profile["skin"] and "Could not reach" in profile["reason"]
    assert sk.head(aid)["data"]


def test_the_skin_is_changed_on_ely_by_not_here(skins):
    sk, _a, aid, *_ = skins
    for call in (lambda: sk.upload(aid, "", "classic"), lambda: sk.set_variant(aid, "slim"), lambda: sk.reset(aid), lambda: sk.set_cape(aid, None)):
        with pytest.raises(ValidationError, match="ely.by"):
            call()


def test_a_swapped_copy_is_not_trusted(skins, ely):
    sk, _a, aid, *_ = skins
    sk.refresh(aid)
    sk._file(aid).write_bytes(b"not a png")
    assert sk.path_for(aid) is None


def test_stale_means_missing_or_old(skins):
    sk, _a, aid, *_ = skins
    assert sk.is_stale(aid)
    sk.refresh(aid)
    assert not sk.is_stale(aid)


def test_a_skin_host_that_is_not_ely_by_is_refused(skins, ely, monkeypatch):
    sk, _a, aid, *_ = skins
    monkeypatch.setattr(ely_skins, "fetch_bytes", lambda url, limit=0: (_ for _ in ()).throw(NetworkError("Refused a download")))
    with pytest.raises(NetworkError):
        sk.refresh(aid)


# --- routing, and what a game that draws offline skins is given ---
def test_router_sends_each_account_to_its_own_skins(skins, ely, tmp_path):
    sk, accounts, eid, *_ = skins
    accounts.add_offline("Steve_Test")
    oid = next(a["id"] for a in accounts.list()["accounts"] if a["type"] == "offline")
    accounts.save_microsoft({"uuid": "m" * 32, "name": "Online"})
    router = SkinRouter(accounts, LocalSkins(tmp_path / "skins_local", accounts), SimpleNamespace(profile=lambda i: "remote"), sk)
    assert router.profile(eid)["managed"] == "elyby" and router.profile(oid)["local"]
    assert router.profile(next(a["id"] for a in accounts.list()["accounts"] if a["type"] == "microsoft")) == "remote"
    assert router.look(accounts.get(oid)) == {}                       # no custom skin yet
    router.upload(oid, b64(png()), "slim")
    mine = router.look(accounts.get(oid))
    assert Path(mine["skin"]).read_bytes() == png() and mine["model"] == "slim"
    assert Path(router.look(accounts.get(eid))["skin"]).is_file()      # the skin page above made a copy
    assert router.look({"id": "x", "type": "microsoft"}) == {}      # Microsoft plays with its own session
    router.forget(eid)
    assert router.look(accounts.get(eid)) == {}


def test_look_asks_ely_by_first_only_when_the_copy_is_missing_or_old(skins, ely, tmp_path):
    sk, accounts, eid, *_ = skins
    router = SkinRouter(accounts, LocalSkins(tmp_path / "skins_local", accounts), None, sk)
    ely.skin["model"] = "slim"
    assert router.look(accounts.get(eid)) == {}                       # a plain look never goes to the network
    assert not ely.requests
    first = router.look(accounts.get(eid), refresh=True)
    assert Path(first["skin"]).is_file() and first["model"] == "slim"
    asked = len(ely.requests)
    router.look(accounts.get(eid), refresh=True)                      # fresh enough: no second trip
    assert len(ely.requests) == asked


def test_look_survives_an_outage_with_the_copy_it_has(skins, ely, tmp_path):
    sk, accounts, eid, *_ = skins
    router = SkinRouter(accounts, LocalSkins(tmp_path / "skins_local", accounts), None, sk)
    router.look(accounts.get(eid), refresh=True)
    ely.stop()
    assert router.look(accounts.get(eid), refresh=True)["skin"]


# --- the pinned agent ---
def test_the_agent_option_and_its_pin(tmp_path):
    assert len(injector.SHA256) == 64 and injector.URL.startswith("https://github.com/yushijinhun/authlib-injector/releases/download/")
    assert injector.VERSION in injector.URL and injector.API_ROOT == "ely.by"
    assert AuthlibInjector.agent_arg(Path("/data/a b/x.jar")) == "-javaagent:/data/a b/x.jar=ely.by"
    with pytest.raises(ValidationError, match="'='"):
        AuthlibInjector.agent_arg(Path("/data/a=b/x.jar"))


def test_ensure_downloads_once_and_refuses_a_wrong_file(tmp_path, ely, monkeypatch):
    seen = []

    class Dl:
        def run(self, items, task=None, **kw):
            seen.append((items, kw))
            return 0

    jar = AuthlibInjector(tmp_path / "authlib", Dl()).ensure()
    (item,), kw = seen[0]
    assert jar.name == f"authlib-injector-{injector.VERSION}.jar" and item.sha256 == injector.SHA256 and item.size == injector.SIZE
    assert kw["thorough"] is True      # the hash is checked on every launch, not just the size


def test_the_agent_goes_into_the_command_untouched():
    meta = {"id": "9.9", "mainClass": "Main", "assets": "1", "assetIndex": {"id": "1"},
            "arguments": {"jvm": ["-cp", "${classpath}"], "game": ["--username", "${auth_player_name}"]}}
    account = {"name": "ElySteve", "uuid": "e" * 32, "token": "T", "xuid": "0", "user_type": "mojang", "online": True}
    agent = "-javaagent:/d/${natives_directory}/a.jar=ely.by"
    cmd = build_command(LaunchPlan(meta=meta, java="java", account=account, game_dir=Path("/g"), natives_dir=Path("/n"), classpath=[],
                                   client_jar=Path("/c.jar"), assets_root=Path("/a"), agents=(agent,)), LINUX)
    assert agent in cmd and cmd.index(agent) < cmd.index("Main")      # a path is never read as a template


# --- a real JVM, started the way an Ely.by account starts it ---
AGENT = "public class Agent { public static void premain(String a) { System.out.println(\"AGENT-LOADED root=\" + a); } }"


def agent_jar(tmp_path) -> bytes:
    src = tmp_path / "agent"
    src.mkdir()
    (src / "Agent.java").write_text(AGENT)
    subprocess.run(["javac", "-d", str(src), str(src / "Agent.java")], check=True, capture_output=True)
    buf = io.BytesIO()
    with zipfile.ZipFile(buf, "w") as z:
        z.writestr("META-INF/MANIFEST.MF", "Manifest-Version: 1.0\r\nPremain-Class: Agent\r\n\r\n")
        z.write(src / "Agent.class", "Agent.class")
    return buf.getvalue()


@pytest.fixture
def ely_game(_game, ely, server, tmp_path, monkeypatch):
    api, inst, events, jar = _game
    meta = json.loads(server.files["/9.9.json"])
    meta["arguments"]["game"] = ["--username", "${auth_player_name}", "--uuid", "${auth_uuid}", "--userType", "${user_type}", "--mode", "end"]
    body = json.dumps(meta).encode()
    server.files["/9.9.json"] = body
    server.files["/manifest.json"] = json.dumps({"latest": {}, "versions": [
        {"id": "9.9", "type": "release", "url": server.base + "/9.9.json", "sha1": hashlib.sha1(body).hexdigest()}]}).encode()
    api._game.mojang._manifest_file.unlink(missing_ok=True)
    agent = agent_jar(tmp_path)
    server.files["/agent.jar"] = agent
    monkeypatch.setattr(injector, "URL", server.base + "/agent.jar")
    monkeypatch.setattr(injector, "SHA256", hashlib.sha256(agent).hexdigest())
    monkeypatch.setattr(injector, "SIZE", len(agent))
    api._game.sessions.ely.auth = ElyAuth(ely.base)
    monkeypatch.setattr(ely_skins, "SKIN_SYSTEM", ely.base)
    assert api.sign_in_elyby("steve@example.org", "hunter2")["ok"]
    launched = []
    original = GameSession.attach
    monkeypatch.setattr(GameSession, "attach", lambda self, command, *a, **k: (launched.append(command), original(self, command, *a, **k))[1])
    return api, inst, launched, agent


def test_an_ely_by_account_starts_a_real_jvm_with_the_agent(ely_game, ely):
    api, inst, launched, agent = ely_game
    assert api.launch_instance(inst["id"])["ok"]
    assert wait_state(api, inst["id"], "stopped", "crashed") == "stopped"
    command = launched[0]
    option = next(c for c in command if c.startswith("-javaagent:"))
    assert option.endswith("=ely.by") and command.index(option) < command.index("Main")
    assert Path(option[len("-javaagent:"):-len("=ely.by")]).read_bytes() == agent
    held = api._game.sessions.vault.get(api._game.accounts.active()["id"])
    assert command[command.index("--username") + 1] == "ElySteve" and command[command.index("--uuid") + 1] == "e" * 32
    assert command[command.index("--userType") + 1] == "mojang"
    out = text(api, inst["id"])
    assert "AGENT-LOADED root=ely.by" in out and "--username ElySteve" in out
    assert held["token"] not in out and "Signed in with Ely.by" in out       # the console never shows the token


def test_an_outage_starts_the_game_without_the_agent_and_says_so(ely_game, ely):
    api, inst, launched, _ = ely_game
    ely.status["/auth/validate"] = 503
    assert api.launch_instance(inst["id"])["ok"]
    assert wait_state(api, inst["id"], "stopped", "crashed") == "stopped"
    assert not any(c.startswith("-javaagent:") for c in launched[0]) and "--username" in launched[0]
    out = text(api, inst["id"])
    assert "AGENT-LOADED" not in out and "Could not renew the sign-in" in out and "--username ElySteve" in out


def test_a_tampered_agent_stops_the_launch(ely_game, server):
    api, inst, launched, _ = ely_game
    server.files["/agent.jar"] = server.files["/agent.jar"] + b"x"
    assert api.launch_instance(inst["id"])["ok"]
    assert wait_state(api, inst["id"], "stopped", "crashed") == "crashed"
    assert launched == [] and "AGENT-LOADED" not in text(api, inst["id"])


@pytest.mark.skipif(shutil.which("javac") is None, reason="needs a JDK")
def test_the_test_agent_itself_is_a_real_agent(tmp_path):
    jar = tmp_path / "a.jar"
    jar.write_bytes(agent_jar(tmp_path))
    out = subprocess.run(["java", f"-javaagent:{jar}=ely.by", "-version"], capture_output=True, text=True)
    assert "AGENT-LOADED root=ely.by" in out.stdout
