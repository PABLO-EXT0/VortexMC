"""The notification center: persistence, the 50-item cap, duplicates, hostile files, and what feeds it."""
import json
import time

from healthfx import Rig
from vortexmc.api import Api
from vortexmc.core.events import EventBus
from vortexmc.services.notifications import MAX_ITEMS, Notifications


def make(tmp_path, bus=None):
    bus = bus or EventBus()
    return Notifications(tmp_path / "n.json", bus), bus


def test_items_persist_newest_first_and_unread_counts(tmp_path):
    n, _ = make(tmp_path)
    n.add("download", "Download finished", "Installing Java 21", tone="success")
    n.add("crash", "Skyblock crashed", "boom", tone="danger", action={"type": "analyze", "instance_id": "abc"})
    again, _ = make(tmp_path)                         # a new process reads the same file
    view = again.view()
    assert [i["title"] for i in view["items"]] == ["Skyblock crashed", "Download finished"]
    assert view["unread"] == 2 and view["items"][0]["action"] == {"type": "analyze", "instance_id": "abc"}


def test_keeps_only_the_newest_fifty(tmp_path):
    n, _ = make(tmp_path)
    for i in range(MAX_ITEMS + 7):
        n.add("download", f"item {i}")
    items = n.view()["items"]
    assert len(items) == MAX_ITEMS == 50
    assert items[0]["title"] == f"item {MAX_ITEMS + 6}" and items[-1]["title"] == "item 7"
    assert len(json.loads((tmp_path / "n.json").read_text())["items"]) == 50


def test_mark_read_mark_all_dismiss_and_clear_emit_events(tmp_path):
    n, bus = make(tmp_path)
    seen = []
    bus.subscribe(lambda name, data: seen.append(data["unread"]), "notifications")
    a = n.add("update", "A")
    b = n.add("update", "B")
    assert n.mark_read(a["id"]) and not n.mark_read(a["id"]) and not n.mark_read("nope")
    assert n.mark_all_read() == 1 and n.view()["unread"] == 0
    assert n.dismiss(b["id"]) and not n.dismiss(b["id"])
    assert n.clear() == 1 and n.view()["items"] == []
    assert seen[:3] == [1, 2, 1]          # every change is announced, no-ops are not


def test_a_key_blocks_unread_duplicates_but_not_after_reading(tmp_path):
    n, _ = make(tmp_path)
    first = n.add("crash", "Crashed", key="crash:x")
    assert n.add("crash", "Crashed again", key="crash:x") is None
    n.mark_read(first["id"])
    assert n.add("crash", "Crashed a third time", key="crash:x") is not None
    n.add("update", "0.2.0", key="update:0.2.0", once=True)
    n.mark_all_read()
    assert n.add("update", "0.2.0", key="update:0.2.0", once=True) is None     # told once per version, read or not


def test_text_is_capped_and_actions_come_from_a_fixed_list(tmp_path):
    n, _ = make(tmp_path)
    item = n.add("crash", "x" * 500, "y\n\n" + "z" * 900, action={"type": "analyze", "instance_id": "i" * 200})
    assert len(item["title"]) == 120 and len(item["body"]) == 280 and "\n" not in item["body"]
    assert len(item["action"]["instance_id"]) == 64
    for bad in ({"type": "open_url", "url": "https://evil.example"}, {"type": "analyze"}, "analyze", {"type": 5}):
        assert n.add("crash", "t", action=bad)["action"] is None
    assert n.add("nonsense", "t") is None and n.add("crash", "   ") is None


def test_a_damaged_or_hostile_file_never_breaks_startup(tmp_path):
    path = tmp_path / "n.json"
    path.write_text("{not json")
    assert Notifications(path, EventBus()).view() == {"items": [], "unread": 0}
    path.write_text(json.dumps({"items": ["x", 5, {"kind": "download"}, {"id": "k", "kind": "bogus", "title": "t"},
                                          {"id": "ok", "kind": "update", "title": "fine", "time": "soon", "read": "yes", "tone": "loud",
                                           "action": {"type": "view_update", "extra": "<script>"}}]}))
    items = Notifications(path, EventBus()).view()["items"]
    assert len(items) == 1
    assert items[0]["read"] is False and items[0]["tone"] == "info" and items[0]["time"] == 0.0
    assert items[0]["action"] == {"type": "view_update"}


def task(state, name="Installing Java 21", ident="t1", error=None):
    return {"id": ident, "name": name, "state": state, "error": error}


def test_finished_downloads_are_recorded_once_and_other_tasks_are_ignored(tmp_path):
    n, bus = make(tmp_path)
    n.attach()
    bus.emit("task", task("running"))
    bus.emit("task", task("done"))
    bus.emit("task", task("done"))                                        # the same task reported again
    bus.emit("task", task("done", "Launching Skyblock", "t2"))            # starting a game is not a download
    bus.emit("task", task("done", "Backing up world", "t3"))
    bus.emit("task", task("cancelled", "Installing Fabric for X", "t4"))
    bus.emit("task", task("done", "Updating VortexMC", "t5"))
    items = n.view()["items"]
    assert [(i["title"], i["body"], i["tone"]) for i in items] == [("Download finished", "Installing Java 21", "success")]


def test_a_failed_download_says_why(tmp_path):
    n, bus = make(tmp_path)
    n.attach()
    bus.emit("task", task("error", "Adding to Skyblock", "t9", "Could not reach Modrinth"))
    item = n.view()["items"][0]
    assert item["title"] == "Download failed" and "Could not reach Modrinth" in item["body"] and item["tone"] == "danger"


def test_an_update_is_announced_once_per_version(tmp_path):
    n, bus = make(tmp_path)
    n.attach()
    status = {"state": "available", "latest": "0.2.0", "notes": "Faster lists.\nMore."}
    bus.emit("update", status)
    bus.emit("update", status)
    bus.emit("update", {"state": "current", "latest": "0.2.0"})
    bus.emit("update", {**status, "latest": "0.3.0"})
    assert [i["title"] for i in n.view()["items"]] == ["VortexMC 0.3.0 is available", "VortexMC 0.2.0 is available"]
    assert n.view()["items"][1]["body"] == "Faster lists." and n.view()["items"][1]["action"] == {"type": "view_update"}


def test_a_crash_becomes_a_notification_with_the_analyzers_summary(ctx):
    rig = Rig(ctx)
    app = rig.api._app
    rig.g.crashes.record_exit(rig.id, time.time() - 5, 1, True, ["Suspected Mods: Bad Mod (bad)", "java.lang.IllegalStateException: boom"])
    item = app.notifications.view()["items"][0]
    assert item["kind"] == "crash" and item["title"] == "T crashed" and "Likely: bad" in item["body"]
    assert item["action"] == {"type": "analyze", "instance_id": rig.id}
    rig.g.crashes.record_exit(rig.id, time.time() - 5, 1, True, ["x"])         # still unread: no pile-up
    assert len(app.notifications.view()["items"]) == 1
    rig.g.crashes.record_exit(rig.id, time.time() - 120, 0, False, [])        # a clean run says nothing
    assert len(app.notifications.view()["items"]) == 1


def test_missing_game_files_suggest_a_repair_once(ctx):
    rig = Rig(ctx)
    app = rig.api._app
    rig.g.health.on_repair(rig.id, "T", {"title": "3 game files missing or damaged"})
    rig.g.health.on_repair(rig.id, "T", {"title": "3 game files missing or damaged"})
    items = app.notifications.view()["items"]
    assert len(items) == 1 and items[0]["kind"] == "repair" and items[0]["action"] == {"type": "repair", "instance_id": rig.id}


def test_the_bridge_lists_reads_and_clears(ctx):
    api = Api(ctx)
    note = api._app.notifications.add("update", "VortexMC 9 is available", key="update:9", once=True)
    assert api.list_notifications()["data"]["unread"] == 1
    assert api.mark_notification_read(note["id"])["data"]["unread"] == 0
    assert api.mark_notification_read("")["ok"] is False
    api._app.notifications.add("download", "two")
    assert api.mark_all_notifications_read()["data"]["unread"] == 0
    assert len(api.dismiss_notification(note["id"])["data"]["items"]) == 1
    assert api.clear_notifications()["data"] == {"items": [], "unread": 0}
