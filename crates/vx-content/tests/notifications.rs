//! Port of test_notifications.py (the service half): persistence, the 50-item cap, duplicates, hostile files, and what
//! feeds it. The crash, repair and bridge cases need the whole app and live in vx-shell/tests/home_api.rs.

use serde_json::{json, Value};
use std::path::Path;
use std::sync::{Arc, Mutex};
use vx_content::notifications::{Add, Notifications, MAX_ITEMS};
use vx_core::events::EventBus;

fn make(dir: &Path) -> (Arc<Notifications>, EventBus) {
    let bus = EventBus::new();
    (Notifications::new(dir.join("n.json"), bus.clone()), bus)
}

fn plain() -> Add<'static> {
    Add::default()
}

#[test]
fn items_persist_newest_first_and_unread_counts() {
    let d = tempfile::tempdir().unwrap();
    let (n, _) = make(d.path());
    n.add(
        "download",
        "Download finished",
        "Installing Java 21",
        Add {
            tone: "success",
            ..plain()
        },
    );
    n.add(
        "crash",
        "Skyblock crashed",
        "boom",
        Add {
            tone: "danger",
            action: json!({"type": "analyze", "instance_id": "abc"}),
            ..plain()
        },
    );
    let (again, _) = make(d.path()); // a new process reads the same file
    let view = again.view();
    let titles: Vec<&str> = view["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|i| i["title"].as_str().unwrap())
        .collect();
    assert_eq!(titles, ["Skyblock crashed", "Download finished"]);
    assert_eq!(view["unread"], 2);
    assert_eq!(
        view["items"][0]["action"],
        json!({"type": "analyze", "instance_id": "abc"})
    );
}

#[test]
fn keeps_only_the_newest_fifty() {
    let d = tempfile::tempdir().unwrap();
    let (n, _) = make(d.path());
    for i in 0..MAX_ITEMS + 7 {
        n.add("download", &format!("item {i}"), "", plain());
    }
    let items = n.view()["items"].as_array().unwrap().clone();
    assert!(items.len() == MAX_ITEMS && MAX_ITEMS == 50);
    assert_eq!(items[0]["title"], format!("item {}", MAX_ITEMS + 6));
    assert_eq!(items[items.len() - 1]["title"], "item 7");
    let saved: Value =
        serde_json::from_str(&std::fs::read_to_string(d.path().join("n.json")).unwrap()).unwrap();
    assert_eq!(saved["items"].as_array().unwrap().len(), 50);
}

#[test]
fn mark_read_mark_all_dismiss_and_clear_emit_events() {
    let d = tempfile::tempdir().unwrap();
    let (n, bus) = make(d.path());
    let seen = Arc::new(Mutex::new(vec![]));
    let s = seen.clone();
    bus.subscribe(
        move |_, data| s.lock().unwrap().push(data["unread"].as_u64().unwrap()),
        Some("notifications"),
    );
    let a = n.add("update", "A", "", plain()).unwrap();
    let b = n.add("update", "B", "", plain()).unwrap();
    let (ai, bi) = (a["id"].as_str().unwrap(), b["id"].as_str().unwrap());
    assert!(n.mark_read(ai) && !n.mark_read(ai) && !n.mark_read("nope"));
    assert!(n.mark_all_read() == 1 && n.view()["unread"] == 0);
    assert!(n.dismiss(bi) && !n.dismiss(bi));
    assert!(n.clear() == 1 && n.view()["items"] == json!([]));
    assert_eq!(seen.lock().unwrap()[..3], [1, 2, 1]); // every change is announced, no-ops are not
}

#[test]
fn clear_read_removes_read_items_and_keeps_unread_ones() {
    let d = tempfile::tempdir().unwrap();
    let (n, bus) = make(d.path());
    let seen = Arc::new(Mutex::new(vec![]));
    let s = seen.clone();
    bus.subscribe(
        move |_, data| {
            s.lock()
                .unwrap()
                .push(data["items"].as_array().unwrap().len())
        },
        Some("notifications"),
    );
    let a = n.add("update", "A", "", plain()).unwrap();
    let b = n.add("update", "B", "", plain()).unwrap();
    n.add("update", "C", "", plain());
    n.mark_read(a["id"].as_str().unwrap());
    n.mark_read(b["id"].as_str().unwrap());
    seen.lock().unwrap().clear();
    assert_eq!(n.clear_read(), 2);
    let view = n.view();
    let titles: Vec<&str> = view["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|i| i["title"].as_str().unwrap())
        .collect();
    assert_eq!(titles, ["C"]);
    assert_eq!(view["unread"], 1);
    assert_eq!(n.clear_read(), 0); // only unread left
                                   // the removal is saved, so a new process sees the same list
    let (again, _) = make(d.path());
    assert_eq!(again.view()["items"].as_array().unwrap().len(), 1);
    assert_eq!(seen.lock().unwrap()[..], [1]); // announced for the real change only, not for the no-op
}

#[test]
fn a_key_blocks_unread_duplicates_but_not_after_reading() {
    let d = tempfile::tempdir().unwrap();
    let (n, _) = make(d.path());
    let key = |k| Add { key: k, ..plain() };
    let first = n.add("crash", "Crashed", "", key("crash:x")).unwrap();
    assert!(n
        .add("crash", "Crashed again", "", key("crash:x"))
        .is_none());
    n.mark_read(first["id"].as_str().unwrap());
    assert!(n
        .add("crash", "Crashed a third time", "", key("crash:x"))
        .is_some());
    let once = || Add {
        key: "update:0.2.0",
        once: true,
        ..plain()
    };
    n.add("update", "0.2.0", "", once());
    n.mark_all_read();
    assert!(n.add("update", "0.2.0", "", once()).is_none()); // told once per version, read or not
}

#[test]
fn text_is_capped_and_actions_come_from_a_fixed_list() {
    let d = tempfile::tempdir().unwrap();
    let (n, _) = make(d.path());
    let body = format!("y\n\n{}", "z".repeat(900));
    let item = n
        .add(
            "crash",
            &"x".repeat(500),
            &body,
            Add {
                action: json!({"type": "analyze", "instance_id": "i".repeat(200)}),
                ..plain()
            },
        )
        .unwrap();
    assert!(
        item["title"].as_str().unwrap().chars().count() == 120
            && item["body"].as_str().unwrap().chars().count() == 280
    );
    assert!(!item["body"].as_str().unwrap().contains('\n'));
    assert_eq!(item["action"]["instance_id"].as_str().unwrap().len(), 64);
    for bad in [
        json!({"type": "open_url", "url": "https://evil.example"}),
        json!({"type": "analyze"}),
        json!("analyze"),
        json!({"type": 5}),
    ] {
        assert!(
            n.add(
                "crash",
                "t",
                "",
                Add {
                    action: bad.clone(),
                    ..plain()
                }
            )
            .unwrap()["action"]
                .is_null(),
            "{bad}"
        );
    }
    assert!(
        n.add("nonsense", "t", "", plain()).is_none()
            && n.add("crash", "   ", "", plain()).is_none()
    );
}

#[test]
fn a_damaged_or_hostile_file_never_breaks_startup() {
    let d = tempfile::tempdir().unwrap();
    let path = d.path().join("n.json");
    std::fs::write(&path, "{not json").unwrap();
    assert_eq!(
        Notifications::new(&path, EventBus::new()).view(),
        json!({"items": [], "unread": 0})
    );
    std::fs::write(&path, json!({"items": ["x", 5, {"kind": "download"}, {"id": "k", "kind": "bogus", "title": "t"},
        {"id": "ok", "kind": "update", "title": "fine", "time": "soon", "read": "yes", "tone": "loud",
         "action": {"type": "view_update", "extra": "<script>"}}]}).to_string()).unwrap();
    let items = Notifications::new(&path, EventBus::new()).view()["items"]
        .as_array()
        .unwrap()
        .clone();
    assert_eq!(items.len(), 1);
    assert!(items[0]["read"] == false && items[0]["tone"] == "info" && items[0]["time"] == 0.0);
    assert_eq!(items[0]["action"], json!({"type": "view_update"}));
}

fn task(state: &str, name: &str, id: &str, error: Value) -> Value {
    json!({"id": id, "name": name, "state": state, "error": error})
}

/// A lookup that knows one instance, "abc", as "Skyblock".
fn named(n: &Notifications) {
    *n.instance_name.lock().unwrap() = Some(Arc::new(|id: &str| {
        (id == "abc").then(|| "Skyblock".to_string())
    }));
}

#[test]
fn finished_downloads_are_recorded_once_and_other_tasks_are_ignored() {
    let d = tempfile::tempdir().unwrap();
    let (n, bus) = make(d.path());
    n.attach();
    let t = |s: &str, name: &str, id: &str| bus.emit("task", task(s, name, id, Value::Null));
    t("running", "Installing Java 21", "t1");
    t("done", "Installing Java 21", "t1");
    t("done", "Installing Java 21", "t1"); // the same task reported again
    t("done", "Launching Skyblock", "t2"); // starting a game is not a download
    t("done", "Backing up world", "t3");
    t("cancelled", "Installing Fabric for X", "t4");
    t("done", "Updating VortexMC", "t5");
    let items = n.view()["items"].as_array().unwrap().clone();
    let got: Vec<(&str, &str, &str)> = items
        .iter()
        .map(|i| {
            (
                i["title"].as_str().unwrap(),
                i["body"].as_str().unwrap(),
                i["tone"].as_str().unwrap(),
            )
        })
        .collect();
    assert_eq!(got, [("Installed Java 21", "", "success")]);
}

#[test]
fn each_task_verb_reads_as_done_and_as_failed() {
    let d = tempfile::tempdir().unwrap();
    let (n, bus) = make(d.path());
    n.attach();
    let cases = [
        (
            "Installing Java 21",
            "Installed Java 21",
            "Could not install Java 21",
        ),
        (
            "Adding to Skyblock",
            "Added to Skyblock",
            "Could not add to Skyblock",
        ),
        (
            "Downloading the modpack",
            "Downloaded the modpack",
            "Could not download the modpack",
        ),
        (
            "Setting up Skyblock",
            "Set up Skyblock",
            "Could not set up Skyblock",
        ),
        (
            "Changing version...",
            "Changed version...",
            "Could not change version...",
        ),
        (
            "Reinstalling the loader",
            "Reinstalled the loader",
            "Could not reinstall the loader",
        ),
        (
            "Updating Horizon mods",
            "Updated Horizon mods",
            "Could not update Horizon mods",
        ),
        (
            "Preparing Horizon",
            "Horizon is ready",
            "Could not prepare Horizon",
        ),
    ];
    for (i, (name, _, _)) in cases.iter().enumerate() {
        bus.emit("task", task("done", name, &format!("ok{i}"), Value::Null));
        bus.emit(
            "task",
            task("error", name, &format!("bad{i}"), json!("Nope")),
        );
    }
    let titles: Vec<String> = n.view()["items"]
        .as_array()
        .unwrap()
        .iter()
        .rev()
        .map(|i| i["title"].as_str().unwrap().to_string())
        .collect();
    let want: Vec<String> = cases
        .iter()
        .flat_map(|(_, done, failed)| [done.to_string(), failed.to_string()])
        .collect();
    assert_eq!(titles, want);
}

#[test]
fn a_finished_task_says_how_long_it_took() {
    let d = tempfile::tempdir().unwrap();
    let (n, bus) = make(d.path());
    n.attach();
    let timed = |id: &str, start: f64, end: f64| {
        let mut t = task("done", "Installing Java 21", id, Value::Null);
        t["started"] = json!(start);
        t["finished"] = json!(end);
        t
    };
    bus.emit("task", timed("a", 1000.0, 1042.4)); // 42 s
    bus.emit("task", timed("b", 1000.0, 1185.0)); // 3 min 5 s
    bus.emit("task", timed("c", 1000.0, 1180.0)); // exactly 3 min
    let bodies: Vec<String> = n.view()["items"]
        .as_array()
        .unwrap()
        .iter()
        .rev()
        .map(|i| i["body"].as_str().unwrap().to_string())
        .collect();
    assert_eq!(bodies, ["Took 42 s", "Took 3 min 5 s", "Took 3 min"]);
}

#[test]
fn a_failed_task_gives_its_error_or_says_none_was_given() {
    let d = tempfile::tempdir().unwrap();
    let (n, bus) = make(d.path());
    n.attach();
    bus.emit(
        "task",
        task(
            "error",
            "Adding to Skyblock",
            "t9",
            json!("Could not reach Modrinth"),
        ),
    );
    let item = n.view()["items"][0].clone();
    assert!(
        item["title"] == "Could not add to Skyblock"
            && item["body"] == "Could not reach Modrinth"
            && item["tone"] == "danger"
    );
    bus.emit(
        "task",
        task("error", "Installing Java 21", "t10", json!("  ")),
    );
    let item = n.view()["items"][0].clone();
    assert_eq!(
        item["body"],
        "No reason was given. The launcher log may say more."
    );
}

#[test]
fn a_task_names_its_instance_and_opens_it() {
    let d = tempfile::tempdir().unwrap();
    let (n, bus) = make(d.path());
    named(&n);
    n.attach();
    let mut known = task("done", "Installing Java 21", "t1", Value::Null);
    known["instance_id"] = json!("abc");
    let mut unknown = task("done", "Installing Java 21", "t2", Value::Null);
    unknown["instance_id"] = json!("gone");
    bus.emit("task", known);
    bus.emit("task", unknown);
    let items = n.view()["items"].as_array().unwrap().clone();
    assert_eq!(items[0]["source"], "");
    assert_eq!(items[0]["action"], Value::Null);
    assert_eq!(items[1]["source"], "Skyblock");
    assert_eq!(
        items[1]["action"],
        json!({"type": "open_instance", "instance_id": "abc"})
    );
}

#[test]
fn source_comes_from_the_lookup_for_actions_and_is_capped() {
    let d = tempfile::tempdir().unwrap();
    let (n, _) = make(d.path());
    named(&n);
    let known = n
        .add(
            "crash",
            "t",
            "",
            Add {
                action: json!({"type": "analyze", "instance_id": "abc"}),
                ..plain()
            },
        )
        .unwrap();
    let plain_item = n.add("update", "u", "", plain()).unwrap();
    assert_eq!(known["source"], "Skyblock");
    assert_eq!(plain_item["source"], "");
    // a crash or repair carries its own name; the lookup is only the fallback
    n.crash("abc", &"N".repeat(90), &json!({}));
    let crash = n.view()["items"][0].clone();
    assert_eq!(crash["source"].as_str().unwrap().chars().count(), 60);
    assert_eq!(crash["title"], format!("{} crashed", "N".repeat(60)));
    n.repair_suggested("abc", "", &json!({"title": "Missing libraries"}));
    let repair = n.view()["items"][0].clone();
    assert_eq!(repair["source"], "Skyblock");
    assert_eq!(repair["title"], "Repair suggested for Skyblock");
}

#[test]
fn old_items_without_a_source_load_with_an_empty_one() {
    let d = tempfile::tempdir().unwrap();
    let path = d.path().join("n.json");
    std::fs::write(
        &path,
        json!({"items": [{"id": "old", "kind": "download", "title": "Download finished",
            "body": "Installing Java 21", "time": 5.0}]})
        .to_string(),
    )
    .unwrap();
    let n = Notifications::new(&path, EventBus::new());
    assert_eq!(n.view()["items"][0]["source"], "");
}

#[test]
fn a_failed_download_says_why() {
    let d = tempfile::tempdir().unwrap();
    let (n, bus) = make(d.path());
    n.attach();
    bus.emit(
        "task",
        task(
            "error",
            "Adding to Skyblock",
            "t9",
            json!("Could not reach Modrinth"),
        ),
    );
    let item = n.view()["items"][0].clone();
    assert!(
        item["title"] == "Could not add to Skyblock"
            && item["body"]
                .as_str()
                .unwrap()
                .contains("Could not reach Modrinth")
            && item["tone"] == "danger"
    );
}

#[test]
fn an_update_is_announced_once_per_version() {
    let d = tempfile::tempdir().unwrap();
    let (n, bus) = make(d.path());
    n.attach();
    let status = json!({"state": "available", "latest": "0.2.0", "notes": "Faster lists.\nMore."});
    bus.emit("update", status.clone());
    bus.emit("update", status.clone());
    bus.emit("update", json!({"state": "current", "latest": "0.2.0"}));
    let mut newer = status;
    newer["latest"] = json!("0.3.0");
    bus.emit("update", newer);
    let view = n.view();
    let titles: Vec<&str> = view["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|i| i["title"].as_str().unwrap())
        .collect();
    assert_eq!(
        titles,
        ["VortexMC 0.3.0 is available", "VortexMC 0.2.0 is available"]
    );
    assert_eq!(view["items"][1]["body"], "Faster lists.");
    assert_eq!(view["items"][1]["action"], json!({"type": "view_update"}));
}
