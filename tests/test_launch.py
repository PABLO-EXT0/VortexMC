"""Command building, plus a full run against the fake server with a real JVM and a fake game."""
import hashlib
import io
import json
import shutil
import subprocess
import sys
import time
import zipfile
from pathlib import Path

import pytest

from vortexmc.api import Api
from vortexmc.services import java as java_mod
from vortexmc.services import mojang as mojang_mod
from vortexmc.services.launch import LaunchPlan, build_command, redact
from vortexmc.services.mojang_rules import OsInfo

LINUX = OsInfo("linux", "x86_64", "6.1")
ACCOUNT = {"name": "Steve", "uuid": "abc", "token": "0", "xuid": "0", "user_type": "legacy", "online": False}
MODERN = {
    "id": "26.4", "type": "snapshot", "mainClass": "net.minecraft.client.main.Main",
    "assetIndex": {"id": "36"}, "assets": "36",
    "arguments": {
        "default-user-jvm": ["-XX:MaxRAMPercentage=25"],
        "jvm": [{"rules": [{"action": "allow", "os": {"name": "osx"}}], "value": ["-XstartOnFirstThread"]},
                "-Djava.library.path=${natives_directory}/java", "-cp", "${classpath}"],
        "game": ["--username", "${auth_player_name}", "--accessToken", "${auth_access_token}",
                 {"rules": [{"action": "allow", "features": {"is_demo_user": True}}], "value": "--demo"},
                 {"rules": [{"action": "allow", "features": {"has_custom_resolution": True}}],
                  "value": ["--width", "${resolution_width}", "--height", "${resolution_height}"]}]},
}
LEGACY = {"id": "1.8.9", "mainClass": "net.minecraft.client.main.Main", "assets": "1.8",
          "assetIndex": {"id": "1.8"}, "minecraftArguments":
          "--username ${auth_player_name} --session ${auth_session} --userProperties ${user_properties} --assetsDir ${game_assets}"}


def plan(meta, **kw):
    return LaunchPlan(meta=meta, java="java", account=ACCOUNT, game_dir=Path("/g"), natives_dir=Path("/n"),
                      classpath=[Path("/l/a.jar")], client_jar=Path("/v/c.jar"), assets_root=Path("/a"), **kw)


def test_modern_command():
    cmd = build_command(plan(MODERN, memory_mb=2048), LINUX)
    assert cmd[:3] == ["java", "-XX:MaxRAMPercentage=25", "-Xmx2048M"]
    assert "-Djava.library.path=/n/java" in cmd and "-XstartOnFirstThread" not in cmd
    assert "--demo" not in cmd and "--width" not in cmd
    assert cmd[cmd.index("-cp") + 1].endswith("c.jar") and cmd[cmd.index("--username") + 1] == "Steve"
    assert not any("${" in c for c in cmd)


def test_resolution_and_custom_jvm_replace_defaults():
    cmd = build_command(plan(MODERN, width=1280, height=720, jvm_args="-Dmine=1"), LINUX)
    assert "-XX:MaxRAMPercentage=25" not in cmd and "-Dmine=1" in cmd
    assert cmd[cmd.index("--width") + 1] == "1280"


def test_mac_rule_applies():
    assert "-XstartOnFirstThread" in build_command(plan(MODERN), OsInfo("osx", "arm64", "14"))


def test_log_config_argument_comes_before_main_class():
    cmd = build_command(plan(MODERN, log_arg="-Dlog4j.configurationFile=${path}", log_config=Path("/c.xml")), LINUX)
    assert cmd.index("-Dlog4j.configurationFile=/c.xml") < cmd.index(MODERN["mainClass"])


def test_legacy_command():
    cmd = build_command(plan(LEGACY, width=800, height=600), LINUX)
    assert "-Djava.library.path=/n" in cmd and "-cp" in cmd
    assert cmd[cmd.index("--session") + 1] == "0" and cmd[cmd.index("--userProperties") + 1] == "{}"
    assert cmd[cmd.index("--assetsDir") + 1] == "/a/virtual/1.8" and cmd[-2:] == ["--height", "600"]
    assert not any("${" in c for c in cmd)


def test_redact_hides_tokens():
    assert "secret" not in redact(["java", "--accessToken", "secret", "--x"])


# --- full flow ---
GAME = r"""
public class Main {
  public static void main(String[] a) throws Exception {
    System.out.println("plain startup");
    System.out.println("<log4j:Event logger=\"x\" timestamp=\"1\" level=\"WARN\" thread=\"Render thread\">");
    System.out.println("  <log4j:Message><![CDATA[args " + String.join(" ", a) + "]]></log4j:Message>");
    System.out.println("</log4j:Event>");
    System.out.println("lib=" + System.getProperty("java.library.path"));
    System.out.flush();
    if (a.length > 0 && a[a.length - 1].equals("crash")) throw new RuntimeException("boom");
    if (a.length > 0 && a[a.length - 1].equals("hang")) Thread.sleep(60000);
  }
}
"""
MAJOR = int(subprocess.run(["java", "-XshowSettings:properties", "-version"], capture_output=True, text=True)
            .stderr.split("java.version = ")[1].split(".")[0]) if shutil.which("java") else 0


def jar_with_class(tmp_path) -> bytes:
    src = tmp_path / "src"
    src.mkdir()
    (src / "Main.java").write_text(GAME)
    subprocess.run(["javac", "-d", str(src), str(src / "Main.java")], check=True, capture_output=True)
    buf = io.BytesIO()
    with zipfile.ZipFile(buf, "w") as z:
        z.write(src / "Main.class", "Main.class")
    return buf.getvalue()


def sha1(b):
    return hashlib.sha1(b).hexdigest()


def publish(server, jar: bytes, tail="end"):
    asset = b"sound data"
    h = sha1(asset)
    server.files.update({
        "/client.jar": jar, "/lib.jar": b"PK\x05\x06" + b"\0" * 18, "/log.xml": b"<Configuration/>",
        f"/res/{h[:2]}/{h}": asset})
    index = json.dumps({"objects": {"minecraft/sounds/a.ogg": {"hash": h, "size": len(asset)}}}).encode()
    server.files["/index.json"] = index
    meta = {
        "id": "9.9", "type": "release", "mainClass": "Main", "assets": "1",
        "javaVersion": {"component": "x", "majorVersion": MAJOR},
        "assetIndex": {"id": "1", "url": server.base + "/index.json", "sha1": sha1(index), "size": len(index)},
        "downloads": {"client": {"url": server.base + "/client.jar", "sha1": sha1(jar), "size": len(jar)}},
        "libraries": [{"name": "a:b:1", "downloads": {"artifact": {
            "path": "a/b/1/b-1.jar", "url": server.base + "/lib.jar", "sha1": sha1(server.files["/lib.jar"]),
            "size": len(server.files["/lib.jar"])}}}],
        "logging": {"client": {"argument": "-Dlog4j.configurationFile=${path}", "type": "log4j2-xml", "file": {
            "id": "client.xml", "url": server.base + "/log.xml", "sha1": sha1(b"<Configuration/>"), "size": 16}}},
        "arguments": {"jvm": ["-Djava.library.path=${natives_directory}/java", "-cp", "${classpath}"],
                      "game": ["--username", "${auth_player_name}", "--mode", tail]},
    }
    body = json.dumps(meta).encode()
    server.files["/9.9.json"] = body
    server.files["/manifest.json"] = json.dumps({"latest": {}, "versions": [
        {"id": "9.9", "type": "release", "url": server.base + "/9.9.json", "sha1": sha1(body)}]}).encode()


@pytest.fixture
def game(ctx, server, tmp_path, monkeypatch):
    if not shutil.which("javac"):
        pytest.skip("needs a JDK")
    monkeypatch.setattr(mojang_mod, "MANIFEST_URL", server.base + "/manifest.json")
    monkeypatch.setattr(mojang_mod, "RESOURCES_URL", server.base + "/res")
    events = []
    ctx.bus.subscribe(lambda n, d: events.append((n, d)))
    api = Api(ctx)
    assert api.add_offline_account("Steve")["ok"]
    jar = jar_with_class(tmp_path)
    publish(server, jar)
    inst = api.create_instance({"mc_version": "9.9", "memory_mb": 512})["data"]
    return api, inst, events, jar


def republish(api, server, jar, tail):
    publish(server, jar, tail)
    api._game.mojang._manifest_file.unlink(missing_ok=True)


def wait_state(api, iid, *states, timeout=30):
    end = time.time() + timeout
    while time.time() < end:
        state = api.get_instance(iid)["data"]["state"]
        if state in states:
            return state
        time.sleep(0.05)
    raise AssertionError((api.get_instance(iid), api.get_console(iid)["data"][-5:], api.list_tasks()))


def text(api, iid):
    return "\n".join(l["text"] for l in api.get_console(iid)["data"])


def test_full_launch(game, server):
    api, inst, events, _ = game
    iid = inst["id"]
    assert api.launch_instance(iid)["data"]["state"] == "preparing"
    assert api.launch_instance(iid)["error"]["code"] == "validation"  # already running
    assert wait_state(api, iid, "stopped", "crashed") == "stopped"
    out = text(api, iid)
    assert "plain startup" in out and "[Render thread/WARN] args --username Steve --mode end" in out
    assert "/java" in out and "Game exited with code 0" in out
    assert any(n == "console" for n, _ in events) and any(n == "game" for n, _ in events)
    assert api.get_console(iid, 10_000)["data"] == []
    got = api.get_instance(iid)["data"]
    assert got["last_played"]
    assert Path(api.export_console(iid)["data"]).read_text().count("plain startup") == 1
    before = dict(server.hits)
    api.launch_instance(iid)
    wait_state(api, iid, "stopped", "crashed")
    time.sleep(0.05)
    assert server.hits["/client.jar"] == before["/client.jar"]  # shared cache hit


def test_crash_is_reported(game, server):
    api, inst, _, jar = game
    republish(api, server, jar, "crash")
    assert wait_launch(api, inst) == "crashed"
    assert "RuntimeException: boom" in text(api, inst["id"])
    errors = [l for l in api.get_console(inst["id"])["data"] if l["level"] == "ERROR"]
    assert errors


def wait_launch(api, inst):
    api.launch_instance(inst["id"])
    return wait_state(api, inst["id"], "stopped", "crashed")


def test_stop_and_delete_guard(game, server):
    api, inst, _, jar = game
    republish(api, server, jar, "hang")
    iid = inst["id"]
    api.launch_instance(iid)
    wait_state(api, iid, "running")
    assert api.delete_instance(iid)["error"]["message"] == "Stop the game first"
    api.stop_instance(iid)
    assert wait_state(api, iid, "stopped", "crashed") == "stopped"
    assert api.delete_instance(iid)["ok"]


def test_network_failure_surfaces(game, server):
    api, inst, _, _ = game
    del server.files["/client.jar"]
    assert wait_launch(api, inst) == "crashed"
    assert "client" not in text(api, inst["id"]) or "server replied 404" in text(api, inst["id"])
    tasks = api.list_tasks()["data"]
    assert tasks[-1]["state"] == "error" and "404" in tasks[-1]["error"]


def test_no_account(game):
    api, inst, _, _ = game
    acc = api.list_accounts()["data"]["accounts"][0]
    api.remove_account(acc["id"])
    assert api.launch_instance(inst["id"])["error"]["code"] == "no_account"


def test_java_path_override_warns_on_mismatch(game, server):
    api, inst, _, _ = game
    real = shutil.which("java")
    assert api.update_instance(inst["id"], {"java_path": real}, True)["ok"]
    wait_launch(api, inst)
    api.update_instance(inst["id"], {"java_path": "/no/such/java"}, True)
    blocked = api.launch_instance(inst["id"])   # the pre-launch check already knows this Java does not run
    assert blocked["error"]["code"] == "launch_blocked"
    api.launch_instance(inst["id"], True)
    assert wait_state(api, inst["id"], "stopped", "crashed") == "crashed"
    assert "does not run" in text(api, inst["id"])


def test_missing_java_triggers_managed_install(game, server, monkeypatch):
    api, inst, _, _ = game
    monkeypatch.setattr(java_mod, "system_candidates", lambda: [])
    monkeypatch.setattr(java_mod, "ADOPTIUM", server.base + "/v3")  # nothing published: readable failure
    assert wait_launch(api, inst) == "crashed"
    assert f"no Java {MAJOR} build" in text(api, inst["id"])


def test_signed_in_account_reaches_the_command_line_and_stays_out_of_logs():
    online = {"name": "Alex", "uuid": "abc", "token": "MCTOKEN", "xuid": "2535", "user_type": "msa", "online": True}
    meta = {**MODERN, "arguments": {"game": ["--accessToken", "${auth_access_token}", "--xuid", "${auth_xuid}", "--userType", "${user_type}"], "jvm": []}}
    made = plan(meta)
    made.account = online
    cmd = build_command(made, LINUX)
    assert cmd[cmd.index("--accessToken") + 1] == "MCTOKEN" and cmd[cmd.index("--userType") + 1] == "msa"
    assert "MCTOKEN" not in redact(cmd) and "2535" not in redact(cmd)
