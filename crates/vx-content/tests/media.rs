//! Ports of test_servers.py, test_notifications.py, test_storage_usage.py and the screenshots/quick play parts of
//! test_worlds.py.
mod common;
use common::*;
use serde_json::{json, Value};
use std::io::{Read, Write};
use std::net::TcpListener;
use vx_content::notifications::{Add, Notifications, MAX_ITEMS};
use vx_content::server_ping::{self, flatten, parse_address};
use vx_content::servers::Servers;
use vx_content::storage_usage::{measure, StorageUsage};
use vx_core::events::EventBus;
use vx_core::nbt::{self, Compound, Tag};

fn servers(env: &Env) -> Servers {
    let a = env.active.clone();
    Servers::new(
        env.instances.clone(),
        std::sync::Arc::new(move |i| a.lock().unwrap().iter().any(|x| x == i)),
    )
}

fn entry(pairs: &[(&str, Tag)]) -> Tag {
    let mut c = Compound::default();
    for (k, v) in pairs {
        c.insert(k, v.clone());
    }
    Tag::Compound(c)
}

fn s(x: &str) -> Tag {
    Tag::String(x.into())
}

fn write_servers(env: &Env, inst: &Value, entries: Vec<Tag>) {
    let mut root = Compound::default();
    root.insert("servers", Tag::List(10, entries));
    let p = env
        .instances
        .game_dir(inst["id"].as_str().unwrap())
        .unwrap()
        .join("servers.dat");
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, nbt::dumps("", &root).unwrap()).unwrap();
}

#[test]
fn server_list_round_trip_keeps_other_fields() {
    let env = Env::new();
    let sv = servers(&env);
    let iid = Env::id(&env.a);
    write_servers(
        &env,
        &env.a,
        vec![entry(&[
            ("name", s("Home")),
            ("ip", s("mc.example.com")),
            ("acceptTextures", Tag::Byte(1)),
        ])],
    );
    assert_eq!(
        sv.list(&iid).unwrap(),
        vec![
            json!({"index": 0, "name": "Home", "address": "mc.example.com", "hidden": false, "icon": ""})
        ]
    );
    let rows = sv
        .add(&iid, &json!("Lan"), &json!("192.168.1.5:25566"))
        .unwrap();
    assert_eq!(
        rows.iter()
            .map(|r| r["address"].as_str().unwrap())
            .collect::<Vec<_>>(),
        ["mc.example.com", "192.168.1.5:25566"]
    );
    let path = env.instances.game_dir(&iid).unwrap().join("servers.dat");
    assert!(path.with_file_name("servers.dat_old").is_file());
    let (_, root) = nbt::loads(&std::fs::read(&path).unwrap()).unwrap();
    let Some(Tag::List(elem, l)) = root.get("servers") else {
        panic!()
    };
    assert_eq!(*elem, 10);
    let Tag::Compound(first) = &l[0] else {
        panic!()
    };
    assert_eq!(first.get("acceptTextures"), Some(&Tag::Byte(1)));
    let rows = sv
        .update(&iid, 1, &json!("Lan 2"), &json!("[::1]"))
        .unwrap();
    assert_eq!(
        rows[1],
        json!({"index": 1, "name": "Lan 2", "address": "[::1]", "hidden": false, "icon": ""})
    );
    assert_eq!(
        sv.remove(&iid, 0)
            .unwrap()
            .iter()
            .map(|r| r["name"].clone())
            .collect::<Vec<_>>(),
        [json!("Lan 2")]
    );
    assert_eq!(sv.remove(&iid, 5).unwrap_err().code, "validation");
    env.set_active(&iid);
    assert!(sv
        .add(&iid, &json!("x"), &json!("y"))
        .unwrap_err()
        .message
        .contains("Stop the game first"));
}

#[test]
fn server_list_starts_empty_survives_a_bad_file_and_icons_must_be_png() {
    let env = Env::new();
    let sv = servers(&env);
    let iid = Env::id(&env.a);
    assert!(sv.list(&iid).unwrap().is_empty());
    assert_eq!(
        sv.add(&iid, &json!("First"), &json!("play.example.com:25565"))
            .unwrap()[0]["address"],
        "play.example.com"
    );
    let path = env.instances.game_dir(&iid).unwrap().join("servers.dat");
    std::fs::write(&path, b"garbage").unwrap();
    assert_eq!(sv.list(&iid).unwrap_err().code, "validation");
    use base64::Engine;
    let b = |d: &[u8]| base64::engine::general_purpose::STANDARD.encode(d);
    let good = b(&[b"\x89PNG\r\n\x1a\n".to_vec(), vec![b'0'; 10]].concat());
    write_servers(
        &env,
        &env.a,
        vec![
            entry(&[("name", s("a")), ("ip", s("x")), ("icon", s(&good))]),
            entry(&[("name", s("b")), ("ip", s("y")), ("icon", s(&b(b"<svg>")))]),
        ],
    );
    let rows = sv.list(&iid).unwrap();
    assert_eq!(rows[0]["icon"], format!("data:image/png;base64,{good}"));
    assert_eq!(rows[1]["icon"], "");
}

#[test]
fn parse_address_good_and_bad() {
    for (t, h, p) in [
        ("mc.example.com", "mc.example.com", 25565),
        ("a.b:1234", "a.b", 1234),
        ("[::1]", "::1", 25565),
        ("[2001:db8::1]:25570", "2001:db8::1", 25570),
        ("  host  ", "host", 25565),
    ] {
        assert_eq!(parse_address(&json!(t)).unwrap(), (h.to_string(), p), "{t}");
    }
    let long = "a".repeat(300);
    for bad in [
        json!(""),
        json!("   "),
        json!("a:b"),
        json!("a:0"),
        json!("a:70000"),
        json!("::1"),
        json!("[::1"),
        json!("[nope]"),
        json!("a b"),
        json!("a/b"),
        json!("http://x"),
        json!("x@y"),
        json!(null),
        json!(5),
        json!(long),
    ] {
        assert_eq!(parse_address(&bad).unwrap_err().code, "validation", "{bad}");
    }
}

#[test]
fn motd_is_flattened_to_plain_text() {
    let rich = json!({"text": "§aHello ", "extra": [{"text": "wor", "bold": true}, "ld", {"extra": [{"text": "!"}]}]});
    assert_eq!(flatten(&rich, &mut 200, 0), "Hello world!");
    assert_eq!(
        flatten(&json!("x".repeat(1000)), &mut 50, 0),
        "x".repeat(50)
    );
    assert_eq!(flatten(&json!(42), &mut 50, 0), "");
    let mut deep = json!({"text": "a"});
    for _ in 0..50 {
        deep = json!({"text": "", "extra": [deep]});
    }
    assert_eq!(flatten(&deep, &mut 50, 0), "");
}

fn varint(n: usize) -> Vec<u8> {
    let (mut n, mut out) = (n, vec![]);
    loop {
        let b = (n & 0x7f) as u8;
        n >>= 7;
        out.push(b | if n != 0 { 0x80 } else { 0 });
        if n == 0 {
            return out;
        }
    }
}

/// A Minecraft status server on localhost (one thread, any number of connections).
fn fake_server(reply: Value, mode: &'static str) -> u16 {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = l.local_addr().unwrap().port();
    std::thread::spawn(move || {
        for c in l.incoming().flatten() {
            let mut c = c;
            let _ = c.set_read_timeout(Some(std::time::Duration::from_secs(2)));
            let mut buf = [0u8; 4096];
            let _ = c.read(&mut buf);
            match mode {
                "silent" => std::thread::sleep(std::time::Duration::from_secs(3)),
                "junk" => {
                    let _ = c.write_all(b"HTTP/1.1 200 OK\r\n\r\n");
                }
                "huge" => {
                    let mut v = varint(50_000_000);
                    v.push(0);
                    let _ = c.write_all(&v);
                }
                _ => {
                    let text = reply.to_string();
                    let mut body = varint(0);
                    body.extend(varint(text.len()));
                    body.extend(text.as_bytes());
                    let mut out = varint(body.len());
                    out.extend(body);
                    let _ = c.write_all(&out);
                    let mut p = [0u8; 64];
                    if let Ok(n) = c.read(&mut p) {
                        if n > 0 {
                            let _ = c.write_all(&p[..n]);
                        }
                    }
                }
            }
        }
    });
    port
}

#[test]
fn ping_reads_a_status_reply_and_cleans_hostile_ones() {
    let icon = "data:image/png;base64,iVBORw0KGgo=";
    let p = fake_server(
        json!({"version": {"name": "Paper 1.21.4", "protocol": 769}, "players": {"online": 3, "max": 20},
        "description": {"text": "Hi ", "extra": [{"text": "there"}]}, "favicon": icon}),
        "ok",
    );
    let r = server_ping::ping(&format!("127.0.0.1:{p}"), 3.0);
    assert!(
        r["ok"] == true
            && r["motd"] == "Hi there"
            && r["online"] == 3
            && r["max"] == 20
            && r["version"] == "Paper 1.21.4",
        "{r}"
    );
    assert!(r["favicon"] == icon && r["latency_ms"].as_i64().unwrap() >= 1);
    let p = fake_server(
        json!({"version": {"name": "x".repeat(500)}, "players": {"online": "many", "max": true},
        "description": "<script>alert(1)</script>", "favicon": "data:image/svg+xml;base64,PHN2Zz4="}),
        "ok",
    );
    let r = server_ping::ping(&format!("127.0.0.1:{p}"), 3.0);
    assert!(
        r["ok"] == true
            && r["version"].as_str().unwrap().len() == 40
            && r["online"].is_null()
            && r["max"].is_null()
            && r["favicon"] == ""
    );
    assert_eq!(r["motd"], "<script>alert(1)</script>");
}

#[test]
fn ping_survives_bad_servers_and_failures_are_plain_sentences() {
    for mode in ["junk", "huge"] {
        let p = fake_server(json!({}), mode);
        let r = server_ping::ping(&format!("127.0.0.1:{p}"), 1.0);
        assert!(
            r["ok"] == false && r["error"].as_str().unwrap().contains("Minecraft server"),
            "{mode}: {r}"
        );
    }
    let p = fake_server(json!({}), "silent");
    assert!(server_ping::ping(&format!("127.0.0.1:{p}"), 0.5)["error"]
        .as_str()
        .unwrap()
        .contains("No answer"));
    let free = TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port();
    assert_eq!(
        server_ping::ping(&format!("127.0.0.1:{free}"), 1.0)["ok"],
        false
    );
    assert!(server_ping::ping("a b", 1.0)["error"]
        .as_str()
        .unwrap()
        .contains("address"));
}

#[test]
fn only_listed_servers_are_pinged() {
    let env = Env::new();
    let sv = servers(&env);
    let iid = Env::id(&env.a);
    let p = fake_server(
        json!({"description": "ok", "players": {"online": 1, "max": 2}}),
        "ok",
    );
    sv.add(&iid, &json!("Local"), &json!(format!("127.0.0.1:{p}")))
        .unwrap();
    let res = sv.ping(&iid, None).unwrap();
    assert!(res[0].0 == 0 && res[0].1["ok"] == true && res[0].1["motd"] == "ok");
    assert!(sv.ping(&iid, Some(&[7])).unwrap().is_empty());
}

#[test]
fn home_servers_add_remove_and_survive_a_bad_file() {
    use vx_content::home_servers::HomeServers;
    let d = tempfile::tempdir().unwrap();
    let h = HomeServers::new(d.path().join("home_servers.json"));
    assert!(h.list().is_empty());
    let rows = h
        .add(&json!("Mine"), &json!("play.example.com:25566"))
        .unwrap();
    assert_eq!(rows[0]["address"], "play.example.com:25566");
    assert!(h.add(&json!(""), &json!("x")).is_err());
    let id = rows[0]["id"].as_str().unwrap().to_string();
    assert_eq!(h.get(&id).unwrap()["name"], "Mine");
    assert!(h.remove("nope").is_err());
    assert!(h.remove(&id).unwrap().is_empty());
    std::fs::write(d.path().join("home_servers.json"), "{bad").unwrap();
    assert!(h.list().is_empty());
    for i in 0..12 {
        h.add(&json!(format!("S{i}")), &json!("a.b"))
            .unwrap_or_default();
    }
    assert!(h.add(&json!("13"), &json!("a.b")).is_err());
}

// --- notifications ---
fn make(d: &std::path::Path) -> (std::sync::Arc<Notifications>, EventBus) {
    let bus = EventBus::new();
    (Notifications::new(d.join("n.json"), bus.clone()), bus)
}

#[test]
fn notifications_persist_cap_and_dedupe() {
    let d = tempfile::tempdir().unwrap();
    let (n, _) = make(d.path());
    n.add(
        "download",
        "Download finished",
        "Installing Java 21",
        Add {
            tone: "success",
            ..Default::default()
        },
    );
    n.add(
        "crash",
        "Skyblock crashed",
        "boom",
        Add {
            tone: "danger",
            action: json!({"type": "analyze", "instance_id": "abc"}),
            ..Default::default()
        },
    );
    let (again, _) = make(d.path());
    let v = again.view();
    assert_eq!(
        v["items"]
            .as_array()
            .unwrap()
            .iter()
            .map(|i| i["title"].as_str().unwrap())
            .collect::<Vec<_>>(),
        ["Skyblock crashed", "Download finished"]
    );
    assert!(
        v["unread"] == 2
            && v["items"][0]["action"] == json!({"type": "analyze", "instance_id": "abc"})
    );
    for i in 0..MAX_ITEMS + 7 {
        n.add("download", &format!("item {i}"), "", Default::default());
    }
    let items = n.view()["items"].as_array().unwrap().clone();
    assert!(
        items.len() == 50
            && items[0]["title"] == format!("item {}", MAX_ITEMS + 6)
            && items[49]["title"] == "item 7"
    );
    let first = n
        .add(
            "crash",
            "Crashed",
            "",
            Add {
                key: "crash:x",
                ..Default::default()
            },
        )
        .unwrap();
    assert!(n
        .add(
            "crash",
            "Crashed again",
            "",
            Add {
                key: "crash:x",
                ..Default::default()
            }
        )
        .is_none());
    n.mark_read(first["id"].as_str().unwrap());
    assert!(n
        .add(
            "crash",
            "Crashed a third time",
            "",
            Add {
                key: "crash:x",
                ..Default::default()
            }
        )
        .is_some());
    n.add(
        "update",
        "0.2.0",
        "",
        Add {
            key: "update:0.2.0",
            once: true,
            ..Default::default()
        },
    );
    n.mark_all_read();
    assert!(n
        .add(
            "update",
            "0.2.0",
            "",
            Add {
                key: "update:0.2.0",
                once: true,
                ..Default::default()
            }
        )
        .is_none());
}

#[test]
fn notifications_events_text_caps_and_hostile_files() {
    let d = tempfile::tempdir().unwrap();
    let (n, bus) = make(d.path());
    let seen = std::sync::Arc::new(std::sync::Mutex::new(vec![]));
    let s2 = seen.clone();
    bus.subscribe(
        move |_, v| s2.lock().unwrap().push(v["unread"].as_i64().unwrap()),
        Some("notifications"),
    );
    let a = n.add("update", "A", "", Default::default()).unwrap();
    let b = n.add("update", "B", "", Default::default()).unwrap();
    assert!(
        n.mark_read(a["id"].as_str().unwrap())
            && !n.mark_read(a["id"].as_str().unwrap())
            && !n.mark_read("nope")
    );
    assert_eq!(n.mark_all_read(), 1);
    assert!(n.dismiss(b["id"].as_str().unwrap()) && !n.dismiss(b["id"].as_str().unwrap()));
    assert_eq!(n.clear(), 1);
    assert_eq!(seen.lock().unwrap()[..3], [1, 2, 1]);
    let item = n
        .add(
            "crash",
            &"x".repeat(500),
            &format!("y\n\n{}", "z".repeat(900)),
            Add {
                action: json!({"type": "analyze", "instance_id": "i".repeat(200)}),
                ..Default::default()
            },
        )
        .unwrap();
    assert!(
        item["title"].as_str().unwrap().len() == 120
            && item["body"].as_str().unwrap().len() == 280
            && !item["body"].as_str().unwrap().contains('\n')
    );
    assert_eq!(item["action"]["instance_id"].as_str().unwrap().len(), 64);
    for bad in [
        json!({"type": "open_url", "url": "https://evil.example"}),
        json!({"type": "analyze"}),
        json!("analyze"),
        json!({"type": 5}),
    ] {
        assert!(n
            .add(
                "crash",
                "t",
                "",
                Add {
                    action: bad,
                    ..Default::default()
                }
            )
            .unwrap()["action"]
            .is_null());
    }
    assert!(
        n.add("nonsense", "t", "", Default::default()).is_none()
            && n.add("crash", "   ", "", Default::default()).is_none()
    );
    let path = d.path().join("hostile.json");
    std::fs::write(&path, "{not json").unwrap();
    assert_eq!(
        Notifications::new(&path, EventBus::new()).view(),
        json!({"items": [], "unread": 0})
    );
    std::fs::write(&path, json!({"items": ["x", 5, {"kind": "download"}, {"id": "k", "kind": "bogus", "title": "t"},
        {"id": "ok", "kind": "update", "title": "fine", "time": "soon", "read": "yes", "tone": "loud", "action": {"type": "view_update", "extra": "<script>"}}]}).to_string()).unwrap();
    let items = Notifications::new(&path, EventBus::new()).view()["items"]
        .as_array()
        .unwrap()
        .clone();
    assert!(
        items.len() == 1
            && items[0]["read"] == false
            && items[0]["tone"] == "info"
            && items[0]["time"] == 0.0
    );
    assert_eq!(items[0]["action"], json!({"type": "view_update"}));
}

#[test]
fn what_feeds_the_notification_center() {
    let d = tempfile::tempdir().unwrap();
    let (n, bus) = make(d.path());
    n.attach();
    let task = |state: &str, name: &str, id: &str, err: Value| json!({"id": id, "name": name, "state": state, "error": err});
    bus.emit(
        "task",
        task("running", "Installing Java 21", "t1", Value::Null),
    );
    bus.emit(
        "task",
        task("done", "Installing Java 21", "t1", Value::Null),
    );
    bus.emit(
        "task",
        task("done", "Installing Java 21", "t1", Value::Null),
    );
    bus.emit(
        "task",
        task("done", "Launching Skyblock", "t2", Value::Null),
    );
    bus.emit("task", task("done", "Backing up world", "t3", Value::Null));
    bus.emit(
        "task",
        task("cancelled", "Installing Fabric for X", "t4", Value::Null),
    );
    bus.emit("task", task("done", "Updating VortexMC", "t5", Value::Null));
    let items = n.view()["items"].as_array().unwrap().clone();
    assert_eq!(items.len(), 1);
    assert!(
        items[0]["title"] == "Download finished"
            && items[0]["body"] == "Installing Java 21"
            && items[0]["tone"] == "success"
    );
    bus.emit(
        "task",
        task(
            "error",
            "Adding to Skyblock",
            "t9",
            json!("Could not reach Modrinth"),
        ),
    );
    let item = &n.view()["items"][0];
    assert!(
        item["title"] == "Download failed"
            && item["body"]
                .as_str()
                .unwrap()
                .contains("Could not reach Modrinth")
            && item["tone"] == "danger"
    );
    let status = json!({"state": "available", "latest": "0.2.0", "notes": "Faster lists.\nMore."});
    bus.emit("update", status.clone());
    bus.emit("update", status.clone());
    bus.emit("update", json!({"state": "current", "latest": "0.2.0"}));
    let mut s3 = status.clone();
    s3["latest"] = json!("0.3.0");
    bus.emit("update", s3);
    let titles: Vec<String> = n.view()["items"]
        .as_array()
        .unwrap()
        .iter()
        .take(2)
        .map(|i| i["title"].as_str().unwrap().to_string())
        .collect();
    assert_eq!(
        titles,
        ["VortexMC 0.3.0 is available", "VortexMC 0.2.0 is available"]
    );
    n.crash(
        "abc",
        "Skyblock",
        &json!({"summary": "It broke", "culprits": ["badmod", "other"]}),
    );
    let c = &n.view()["items"][0];
    assert!(
        c["title"] == "Skyblock crashed"
            && c["body"] == "It broke Likely: badmod, other."
            && c["action"]["type"] == "analyze"
    );
}

// --- storage usage, screenshots, quick play ---
#[test]
fn measure_counts_files_skips_links_and_the_report_adds_up() {
    use std::collections::HashSet;
    let d = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(d.path().join("a/b")).unwrap();
    std::fs::write(d.path().join("a/f1"), vec![0u8; 100]).unwrap();
    std::fs::write(d.path().join("a/b/f2"), vec![0u8; 50]).unwrap();
    assert_eq!(measure(d.path(), 1000, &HashSet::new()), (150, true));
    assert!(!measure(d.path(), 1, &HashSet::new()).1);
    assert_eq!(
        measure(
            d.path(),
            1000,
            &[d.path().join("a/b")].into_iter().collect()
        ),
        (100, true)
    );
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(d.path().join("a"), d.path().join("link")).unwrap();
        assert_eq!(measure(d.path(), 1000, &HashSet::new()).0, 150);
    }

    let env = Env::new();
    let small = env.world(&env.a, "Small", 5000, "Small One", "1.21.4", 4189, false);
    let big = env.world(&env.a, "Big", 5000, "Big One", "1.21.4", 4189, false);
    std::fs::write(big.join("region/r.1.1.mca"), vec![2u8; 90_000]).unwrap();
    let g = env.instances.game_dir(&Env::id(&env.a)).unwrap();
    std::fs::create_dir_all(g.join("mods")).unwrap();
    std::fs::write(g.join("mods/m.jar"), vec![b'j'; 2000]).unwrap();
    std::fs::create_dir_all(env.paths.trash_dir().join("abc")).unwrap();
    std::fs::write(env.paths.trash_dir().join("abc/f"), vec![b't'; 300]).unwrap();
    std::fs::create_dir_all(env.paths.trash_dir().join("worlds/w1")).unwrap();
    std::fs::write(env.paths.trash_dir().join("worlds/w1/f"), vec![b'w'; 700]).unwrap();
    let r = StorageUsage::new(env.paths.clone(), env.instances.clone()).report();
    let titles: Vec<_> = r["worlds"]
        .as_array()
        .unwrap()
        .iter()
        .map(|w| w["title"].as_str().unwrap())
        .collect();
    assert_eq!(titles, ["Big One", "Small One"]);
    assert_eq!(r["worlds"][0]["instance_name"], "Alpha");
    let cat = |k: &str| {
        r["categories"]
            .as_array()
            .unwrap()
            .iter()
            .find(|c| c["key"] == k)
            .unwrap()["size"]
            .as_u64()
            .unwrap()
    };
    assert!(cat("worlds") > 90_000 && cat("instances") >= 2000);
    assert_eq!((cat("trash"), cat("world_trash")), (300, 700));
    // Screenshots are their own category and are not counted again under instances (UI-HSS-24).
    std::fs::create_dir_all(g.join("screenshots")).unwrap();
    std::fs::write(g.join("screenshots/s.png"), vec![1u8; 400]).unwrap();
    let shots_report = StorageUsage::new(env.paths.clone(), env.instances.clone()).report();
    let shots = shots_report["categories"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["key"] == "screenshots")
        .unwrap()["size"]
        .as_u64()
        .unwrap();
    assert_eq!(shots, 400);
    assert_eq!(shots_report["instances"][0]["screenshots_size"], 400);
    assert_eq!(r["instances"][0]["horizon"], false);
    let hz = env.paths.root.join("horizon");
    for (d, n) in [
        ("builds", 10),
        ("prepared", 1),
        ("native/tools", 20),
        ("native/rust", 2),
        ("server-jars", 30),
        ("server", 3),
        ("misc", 5),
    ] {
        std::fs::create_dir_all(hz.join(d)).unwrap();
        std::fs::write(hz.join(d).join("f"), vec![0u8; n]).unwrap();
    }
    let r = StorageUsage::new(env.paths.clone(), env.instances.clone()).report();
    let want = json!({"builds": 11, "tools": 22, "server": 33, "other": 5});
    assert_eq!(r["horizon_parts"], want);
    let row = &r["instances"][0];
    assert!(row["world_count"] == 2 && row["worlds_size"].as_u64().unwrap() == cat("worlds"));
    assert_eq!(
        r["total"].as_u64().unwrap(),
        r["categories"]
            .as_array()
            .unwrap()
            .iter()
            .map(|c| c["size"].as_u64().unwrap())
            .sum::<u64>()
    );
    assert!(small.is_dir() && big.is_dir());
}

fn png_bytes(w: u32, h: u32) -> Vec<u8> {
    let mut v = b"\x89PNG\r\n\x1a\n".to_vec();
    v.extend(13u32.to_be_bytes());
    v.extend(b"IHDR");
    v.extend(w.to_be_bytes());
    v.extend(h.to_be_bytes());
    v.extend([8, 6, 0, 0, 0]);
    v.extend([0u8; 8]);
    v.extend(b"\0\0\0\0IEND\xaeB`\x82");
    v
}

#[test]
fn screenshots_list_validate_and_delete() {
    use vx_content::screenshots::Screenshots;
    let env = Env::new();
    let generic = std::sync::Arc::new(vx_content::trash::Trash::new(
        env.paths.clone(),
        env.audit.clone(),
        || json!({"keep_days": 7, "max_mb": 256}),
        None,
        |_| false,
    ));
    let sh = Screenshots::new(
        env.instances.clone(),
        generic.clone(),
        Some(env.paths.cache_dir().join("thumbs")),
    );
    let iid = Env::id(&env.a);
    let dir = env.instances.game_dir(&iid).unwrap().join("screenshots");
    std::fs::create_dir_all(dir.join("debug")).unwrap();
    std::fs::write(dir.join("a.png"), png_bytes(16, 9)).unwrap();
    std::fs::write(dir.join("a-hdr.png"), png_bytes(16, 9)).unwrap();
    std::fs::write(dir.join("fake.png"), b"not an image").unwrap();
    std::fs::write(dir.join(".hidden.png"), png_bytes(4, 4)).unwrap();
    std::fs::write(dir.join("notes.txt"), b"x").unwrap();
    let rows = sh.list(&iid, 0).unwrap();
    assert_eq!(rows.len(), 1);
    assert!(
        rows[0]["name"] == "a.png"
            && rows[0]["hdr"] == true
            && rows[0]["width"] == 16
            && rows[0]["height"] == 9
    );
    let id = rows[0]["id"].clone();
    assert!(sh.signature(&iid).unwrap().starts_with("3:"));
    assert!(sh.file(&iid, &json!("../../etc/passwd")).is_err());
    assert_eq!(
        sh.file(&iid, &json!("0".repeat(24))).unwrap_err().code,
        "not_found"
    );
    assert_eq!(
        sh.served(&iid, id.as_str().unwrap()).unwrap(),
        dir.join("a.png")
    );
    assert!(sh
        .served(&iid, &format!("{}.thumb", id.as_str().unwrap()))
        .is_none());
    let ids = sh.delete(&iid, &id).unwrap();
    assert_eq!(ids.len(), 2, "the HDR copy goes with its picture");
    assert!(!dir.join("a.png").exists() && !dir.join("a-hdr.png").exists());
    generic.restore(&ids[0], "ask").unwrap();
    assert!(dir.join("a.png").exists() || dir.join("a-hdr.png").exists());
    assert!(sh.delete_many(&iid, &json!([])).is_err());
}

#[test]
fn quick_play_resolves_only_saved_worlds_and_servers() {
    use vx_content::home_servers::HomeServers;
    use vx_content::quickplay::{supported, QuickPlay};
    let env = Env::new();
    let sv = std::sync::Arc::new(servers(&env));
    let hs = std::sync::Arc::new(HomeServers::new(env.paths.root.join("home_servers.json")));
    let q = QuickPlay {
        worlds: env.worlds.clone(),
        servers: sv.clone(),
        home_servers: hs.clone(),
    };
    let iid = Env::id(&env.a);
    env.w(&env.a, "World1");
    sv.add(&iid, &json!("S"), &json!("play.example.com:25566"))
        .unwrap();
    let hid = hs.add(&json!("H"), &json!("[::1]:1234")).unwrap()[0]["id"]
        .as_str()
        .unwrap()
        .to_string();
    let req = |v: Value| v.as_object().unwrap().clone();
    assert_eq!(
        q.resolve(&iid, &req(json!({"kind": "world", "folder": "World1"})))
            .unwrap()["singleplayer"],
        "World1"
    );
    assert!(q
        .resolve(&iid, &req(json!({"kind": "world", "folder": "Nope"})))
        .is_err());
    assert_eq!(
        q.resolve(&iid, &req(json!({"kind": "server", "index": 0})))
            .unwrap()["multiplayer"],
        "play.example.com:25566"
    );
    assert!(q
        .resolve(&iid, &req(json!({"kind": "server", "index": 3})))
        .is_err());
    assert_eq!(
        q.resolve(&iid, &req(json!({"kind": "home_server", "id": hid})))
            .unwrap()["multiplayer"],
        "[::1]:1234"
    );
    assert!(q.resolve(&iid, &req(json!({"kind": "evil"}))).is_err());
    assert!(
        supported(&json!({"arguments": {"game": [{"value": ["--quickPlayPath", "x"]}]}}))
            && !supported(&json!({}))
    );
}

#[test]
fn storage_report_is_cached_until_invalidated() {
    let env = Env::new();
    let svc = StorageUsage::new(env.paths.clone(), env.instances.clone());
    let before = svc.cached(false)["total"].as_u64().unwrap();
    std::fs::create_dir_all(env.paths.trash_dir().join("x")).unwrap();
    std::fs::write(env.paths.trash_dir().join("x/f"), vec![b'x'; 500]).unwrap();
    // inside the TTL the old answer is served
    assert_eq!(svc.cached(false)["total"].as_u64().unwrap(), before);
    // a manual refresh measures again
    assert_eq!(svc.cached(true)["total"].as_u64().unwrap(), before + 500);
    std::fs::write(env.paths.trash_dir().join("x/g"), vec![b'y'; 300]).unwrap();
    assert_eq!(svc.cached(false)["total"].as_u64().unwrap(), before + 500);
    // a change reported through invalidate is picked up at once
    svc.invalidate();
    assert_eq!(svc.cached(false)["total"].as_u64().unwrap(), before + 800);
}
