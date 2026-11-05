"""Horizon: signatures, install, prepare, launch and server, against scripts that follow the Launch API."""
import base64
import hashlib
import json
import sys
import time
from types import SimpleNamespace

import pytest

import fakehorizon as fake
from vortexmc.api import Api
from vortexmc.core.fsutil import write_json
from vortexmc.core.errors import ValidationError, VortexError
from vortexmc.services import ed25519, horizon_release as hr
from vortexmc.services.horizon import Horizon, HorizonSetup, exit_hint
from vortexmc.services.horizon_server import HorizonServer

posix = pytest.mark.skipif(sys.platform == "win32", reason="the fake programs are shebang scripts")


@pytest.fixture(autouse=True)
def trust_test_key(monkeypatch):
    monkeypatch.setattr(hr, "RELEASE_KEYS", (fake.PUBLIC,))
    monkeypatch.setattr(hr.signed_digest, "__defaults__", ((fake.PUBLIC,),))


class Done(SimpleNamespace):
    cancelled = False

    def update(self, *a):
        pass

    def check_cancelled(self):
        pass


def add_owner(game):
    """A signed-in owner who is not the selected account, so tests can play offline names behind it."""
    owner = game.accounts.save_microsoft({"name": "Alex", "uuid": "a" * 32, "owner": True})
    game.sessions.vault.put(owner["id"], {"refresh_token": "r", "token": "SECRET", "xuid": "25", "owns": True,
                                          "expires_at": time.time() + 7200})
    game.sessions.auth.owns_game = lambda token: True
    game.sessions.auth.profile = lambda token: {"id": "a" * 32, "name": "Alex"}
    data = game.accounts.list()
    data["active"] = None
    write_json(game.accounts.path, data)
    return owner


@pytest.fixture
def setup(ctx, tmp_path, server, monkeypatch):
    monkeypatch.setenv("VORTEX_MS_LOGIN", "1")
    monkeypatch.setenv("VORTEX_OWNER_GATE", "1")
    api = Api(ctx)
    game = api._game
    version = json.loads(fake.VERSION_JSON)
    version["downloads"]["server"]["url"] = f"{server.base}/server.jar"
    served = json.dumps(version).encode()
    server.files.update({"/server.jar": fake.SERVER_JAR, "/pin.json": served})
    fake.PIN = hashlib.sha1(served).hexdigest()
    h = Horizon(ctx.paths, game.downloader, game.mojang, game.java, release_url=fake.publish(server, fake.archive()),
                asset="horizon-linux-x86_64.tar.gz", pinned_json=f"{server.base}/pin.json?{{sha1}}{{version}}")
    game.mojang.install = lambda meta, folder, task: installs.append(meta)
    installs = []
    game.java.find = lambda major, arch: {"path": str(tmp_path / "jdk" / "bin" / "java")}
    game.horizon, game.launcher.horizon = h, h
    add_owner(game)
    game.horizon_server = HorizonServer(h.root / "server", h)
    return SimpleNamespace(api=api, h=h, game=game, tmp=tmp_path, server=server, installs=installs)


def wait(api, task):
    for _ in range(600):
        t = api._ctx.tasks.get(task["id"])
        if t.finished:
            return t
        time.sleep(0.05)
    raise AssertionError("task never finished")


def prepared(s):
    s.h.setup(Done())


# --- signatures ---
def test_ed25519_rfc8032_vectors():
    pub = bytes.fromhex("d75a980182b10ab7d54bfed3c964073a0ee172f3daa62325af021a68f707511a")
    sig = bytes.fromhex("e5564300c360ac729086e2cc806e828a84877f1eb8e5d974d873e06522490155"
                        "5fb8821590a33bacc61e39701cf9b46bd25bf5f0595bbe24655141438e7a100b")
    assert ed25519.verify(pub, b"", sig)
    assert not ed25519.verify(pub, b"x", sig)
    assert not ed25519.verify(pub, b"", sig[:-1] + b"\x00")
    pub2 = bytes.fromhex("3d4017c3e843895a92b70aa74d1b7ebc9c982ccf2ec4968cc0cd55f12af4660c")
    sig2 = bytes.fromhex("92a009a9f0d4cab8720e820b5f642540a2b27b5416503f8fb3762223ebdb69da"
                         "085ac1e43e15996e458f3613d0f11d8c387b2eaeb4302aeeb00d291612bb0c00")
    assert ed25519.verify(pub2, b"\x72", sig2)


def test_the_built_in_release_key_decodes_to_a_point():
    assert ed25519._decode(base64.b64decode("MU4oiIQcCxkZvbwSjjXs7SySCuM6ywRQ3nGaJYZG0gw=")) is not None


def test_signed_digest_refuses_wrong_key_and_other_tag():
    sums = b"ab" * 32 + b"  a.zip\n"
    good = base64.b64encode(fake.sign(fake.SEED, b"horizon release nightly\n" + sums))
    assert hr.signed_digest(sums, good, "a.zip", (fake.PUBLIC,)) == "ab" * 32
    for sig in (base64.b64encode(fake.sign(b"\x09" * 32, b"horizon release nightly\n" + sums)),
                base64.b64encode(fake.sign(fake.SEED, b"horizon release v1\n" + sums)), b"not base64!"):
        with pytest.raises(VortexError, match="not signed"):
            hr.signed_digest(sums, sig, "a.zip", (fake.PUBLIC,))
    with pytest.raises(VortexError, match="do not list"):
        hr.signed_digest(sums, good, "b.zip", (fake.PUBLIC,))


def test_asset_names_and_release_ids():
    assert hr.asset_name("win32", "AMD64") == "horizon-windows-x64.zip"
    assert hr.asset_name("linux", "x86_64") == "horizon-linux-x86_64.tar.gz"
    assert hr.asset_name("darwin", "arm64") == "horizon-macos-arm64.zip"
    assert hr.asset_name("darwin", "x86_64") == "horizon-macos-x64.zip"
    assert hr.asset_name("linux", "aarch64") is None
    assert hr.release_id("Nightly 2026-10-28 · 0c02067", "f" * 64) == "nightly-2026-10-28-0c02067"
    assert hr.release_id("something else", "f" * 64) == "nightly-ffffffffffff"


# --- install ---
@posix
def test_install_reads_pins_from_the_build(setup):
    build = setup.h._install(Done())
    assert build["id"] == "nightly-2026-11-03-abc1234"
    assert (build["minecraft"], build["java_major"], build["launch_api"]) == ("26.3", 25, "0.1.0")
    status = setup.h.status()
    assert status["step"] == "prepare" and status["minecraft"] == "26.3" and not list(setup.h.tmp.glob("horizon-*"))
    assert setup.h._install(Done())["id"] == build["id"]  # already there: nothing downloaded twice
    assert setup.server.hits["/d/horizon-linux-x86_64.tar.gz"] == 1


@posix
def test_install_refuses_tampered_archive_and_unsigned_release(setup):
    setup.server.files["/d/horizon-linux-x86_64.tar.gz"] = fake.archive(api="0.1.1")  # differs from the signed sums
    with pytest.raises(VortexError):
        setup.h._install(Done())
    assert setup.h.builds() == []
    setup.h.release_url = fake.publish(setup.server, fake.archive(), seed=b"\x01" * 32)
    with pytest.raises(VortexError, match="not signed"):
        setup.h._install(Done())
    release = json.loads(setup.server.files["/release"])
    release["assets"] = [a for a in release["assets"] if a["name"] != "SHA256SUMS.sig"]
    setup.server.files["/release"] = json.dumps(release).encode()
    with pytest.raises(VortexError, match="no signed checksums"):
        setup.h._install(Done())


@posix
@pytest.mark.parametrize("body,message", [
    (lambda: fake.archive(api="0.2.0"), "Launch API 0.2.0"),
    (lambda: fake.archive(client_options=["--resources"]), "lacks options"),
])
def test_install_refuses_builds_it_cannot_drive(setup, body, message):
    setup.h.release_url = fake.publish(setup.server, body())
    with pytest.raises(VortexError, match=message):
        setup.h._install(Done())
    assert setup.h.builds() == []


# --- prepare ---
def prepare_argv(s):
    build = s.h.build()
    lines = (s.h.build_dir(build["id"]) / "prepare.argv").read_text().splitlines()
    return next(json.loads(x) for x in lines if "--prepare" in x)


@posix
def test_setup_is_one_step_and_uses_the_builds_pinned_json(setup):
    build = setup.h.setup(Done())
    assert build["prepared"] and setup.h.status()["step"] == "ready"
    assert setup.installs[0]["id"] == "26.3"
    argv = prepare_argv(setup)
    pinned = argv[argv.index("--version-json") + 1]
    assert pinned.endswith(f"26.3-{fake.PIN}.json") and hashlib.sha1(open(pinned, "rb").read()).hexdigest() == fake.PIN
    assert argv[argv.index("--server-jar") + 1] == str(setup.h.server_jar("26.3"))
    assert argv[argv.index("--java-home") + 1] == str(setup.tmp / "jdk")
    assert argv[argv.index("--progress") + 1] == "json" and "--complete" in argv and "--assets-dir" in argv
    assert setup.h.server_jar("26.3").read_bytes() == fake.SERVER_JAR
    setup.h.setup(Done())  # already current: no second preparation
    assert len(setup.installs) == 1


@posix
def test_setup_refuses_a_version_file_with_the_wrong_hash(setup):
    setup.server.files["/pin.json"] = b"{}"
    with pytest.raises(VortexError, match="wrong checksum"):
        setup.h.setup(Done())
    assert setup.h.status()["step"] == "prepare"


@posix
def test_prepare_failure_shows_the_preparers_reason(setup, monkeypatch):
    setup.h._install(Done())
    monkeypatch.setenv("FAKE_PREPARE", "fail")
    with pytest.raises(VortexError, match="pin mismatch"):
        setup.h.prepare(Done())
    assert setup.h.status()["step"] == "prepare"


@posix
def test_prepare_can_be_cancelled(setup, monkeypatch):
    setup.h._install(Done())
    monkeypatch.setenv("FAKE_PREPARE", "slow")
    tasks = setup.api._ctx.tasks
    task = tasks.start("p", setup.h.prepare)
    time.sleep(0.6)
    tasks.cancel(task.id)
    assert wait(setup.api, task.to_dict()).state == "cancelled"


def test_a_republished_asset_index_of_the_same_size_is_replaced(ctx, server):
    from vortexmc.services.game import GameServices
    game = GameServices(ctx)
    old = b'{"objects": {"a": 1}}'
    index = game.mojang.assets_dir / "indexes" / "34.json"
    index.parent.mkdir(parents=True)
    index.write_bytes(old)
    server.files["/34.json"] = json.dumps({"objects": {}}).ljust(len(old)).encode()
    body = server.files["/34.json"]
    assert len(body) == len(old)
    meta = {"id": "26.3", "assetIndex": {"id": "34", "url": f"{server.base}/34.json", "size": len(body), "sha1": hashlib.sha1(body).hexdigest()}}
    game.mojang.install_assets(meta, ctx.paths.root, None, (0.0, 1.0))
    assert index.read_bytes() == body


# --- launch ---
def run_game(s, instance_id):
    s.api.launch_instance(instance_id)
    for _ in range(200):
        state = s.game.launcher.state(instance_id)
        if state not in ("preparing", "running"):
            return state
        time.sleep(0.05)
    raise AssertionError("game never ended")


@posix
def test_instance_launches_with_listed_options_only(setup):
    prepared(setup)
    setup.game.accounts.add_offline("Steve")
    made = setup.api.create_instance({"type": "horizon", "name": "H"})["data"]
    assert made["type"] == "horizon" and made["mc_version"] == "26.3" and made["horizon_build"] == ""
    setup.api.update_instance(made["id"], {"width": 800, "height": 600})
    assert run_game(setup, made["id"]) == "stopped"
    build = setup.h.build()
    argv = json.loads((setup.h.build_dir(build["id"]) / "client.argv").read_text().splitlines()[-1])
    folder = setup.game.instances.game_dir(made["id"])
    assert argv == ["--resources", str(setup.h.prepared_dir(build["id"])), "--game-dir", str(folder), "--home", str(folder),
                    "--width", "800", "--height", "600"]
    assert (folder / "horizon-player.txt").read_text() == "name:Steve\n"
    text = [e["text"] for e in setup.game.launcher.console(made["id"])]
    assert any("hello from horizon" in t for t in text) and any("offline" in t for t in text)


@posix
def test_session_goes_over_stdin_never_argv(setup, monkeypatch):
    prepared(setup)
    setup.game.accounts.set_active(setup.game.accounts.list()["accounts"][0]["id"])
    made = setup.api.create_instance({"type": "horizon"})["data"]
    run_game(setup, made["id"])
    argv = (setup.h.build_dir(setup.h.build()["id"]) / "client.argv").read_text()
    assert "--session-stdin" in argv and "SECRET" not in argv
    assert (setup.h.build_dir(setup.h.build()["id"]) / "client.argv").exists()
    text = " ".join(e["text"] for e in setup.game.launcher.console(made["id"]))
    assert "***" in text and "SECRET" not in text  # the game received it, the console masks it


def test_play_before_setup_is_a_setup_error_not_a_crash(setup):
    setup.game.accounts.add_offline("Steve")
    made = setup.api.create_instance({"type": "horizon"})["data"]
    res = setup.api.launch_instance(made["id"])
    assert res["ok"] is False and res["error"]["code"] == "horizon_setup"
    assert setup.game.launcher.state(made["id"]) == "idle"


@posix
def test_crash_exit_is_explained(setup):
    prepared(setup)
    setup.game.accounts.add_offline("Steve")
    made = setup.api.create_instance({"type": "horizon"})["data"]
    (setup.game.instances.game_dir(made["id"]) / "exit-code").write_text("101")
    assert run_game(setup, made["id"]) == "crashed"
    text = "\n".join(e["text"] for e in setup.game.launcher.console(made["id"]))
    assert "crash report saved to /x/crash.txt" in text and "crash report's path" in text
    assert exit_hint(0) is None and "VortexMC bug" in exit_hint(2)


def test_mods_list_only_horizon_content_mods(setup, tmp_path):
    folder = tmp_path / "g" / "horizon-mods"
    (folder / "pack").mkdir(parents=True)
    (folder / "pack" / "horizon-mod.toml").write_text("")
    (folder / "a.hmod").write_text("")
    (folder / "b.jar").write_text("")
    assert setup.h.mods(tmp_path / "g") == ["a.hmod", "pack"]


# --- server ---
SERVER = r'''#!/usr/bin/env python3
import json, sys
from pathlib import Path
args = sys.argv[3:]
folder = Path(sys.argv[2])
with (folder / "calls").open("a") as f:
    f.write(json.dumps(args) + "\n")
if args[0] == "init":
    (folder / "server.toml").write_text("")
elif args[:2] == ["status", "--json"]:
    print(json.dumps({"phase": "running", "game": {"tps": 20.0}}))
elif args[0] == "logs":
    print("line one")
elif args[0] == "cmd":
    print("ran")
elif args[0] == "stop":
    print("no server is running", file=sys.stderr); sys.exit(1)
'''


@posix
def test_server_lifecycle(setup):
    prepared(setup)
    build = setup.h.build()
    program = setup.h.program(build["id"], "horizon-server")
    program.write_text(SERVER)
    program.chmod(0o755)
    srv = setup.game.horizon_server
    assert srv.status() == {"available": True, "configured": False, "phase": "stopped", "tps": None}
    with pytest.raises(ValidationError, match="EULA"):
        srv.setup(eula=False, world="w", port=25565, offline=False)
    with pytest.raises(ValidationError):
        srv.setup(eula=True, world="../w", port=25565, offline=False)
    assert srv.setup(eula=True, world="My World", port=25570, offline=True)["phase"] == "running"
    calls = [json.loads(x) for x in (srv.folder / "calls").read_text().splitlines()]
    assert calls[0] == ["init", "--eula", "--yes", "--world", "My World", "--port", "25570", "--offline"]
    assert calls[1] == ["config", "set", f"engine.resources={setup.h.prepared_dir(build['id'])}"]
    assert srv.logs() == ["line one"] and srv.command("/say hi").strip() == "ran"
    with pytest.raises(VortexError, match="no server is running"):
        srv.stop()


def test_server_status_before_install(setup):
    assert setup.game.horizon_server.status()["available"] is False
