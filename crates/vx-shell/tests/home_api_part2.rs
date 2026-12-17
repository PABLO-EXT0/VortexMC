#[test]
fn open_folder_validates_key() {
    let t = t();
    let r = t.call("open_folder", vec![json!("../../etc")]);
    assert!(r["ok"] == false && r["error"]["code"] == "validation");
    assert_eq!(
        t.call("open_folder", vec![json!(123)])["error"]["code"],
        "validation"
    );
}

#[test]
fn demo_task_lifecycle() {
    let t = t();
    let task = t.call("start_demo_task", vec![json!(1)])["data"].clone();
    assert_eq!(task["state"], "running");
    assert_eq!(
        t.call("cancel_task", vec![task["id"].clone()])["data"],
        true
    );
    let mut state = String::new();
    for _ in 0..150 {
        state = t.call("list_tasks", vec![])["data"]
            .as_array()
            .unwrap()
            .iter()
            .find(|x| x["id"] == task["id"])
            .unwrap()["state"]
            .as_str()
            .unwrap()
            .to_string();
        if state != "running" {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    assert_eq!(state, "cancelled");
    assert_eq!(
        t.call("start_demo_task", vec![json!(0)])["error"]["code"],
        "validation"
    );
    assert_eq!(
        t.call("cancel_task", vec![json!("nope")])["error"]["code"],
        "not_found"
    );
}

#[test]
fn only_callables_are_public() {
    // the registry is the public surface: every name registered answers with an envelope, never a missing method
    let t = t();
    let names = t.app.registry.names();
    assert!(names.len() > 250);
    assert_eq!(t.call("no_such_method", vec![])["ok"], false);
    for n in ["app_info", "set_config", "get_log_tail"] {
        assert!(names.contains(&n));
    }
}

// ---------- test_feel_api ----------
#[test]
fn session_round_trip_and_validation() {
    let t = t();
    let ok = t.call("save_session", vec![json!({"route": "/discover", "scroll": 340, "instance": "abc-1", "tab": "mods", "query": "sodium",
        "filters": {"kind": "mod", "sort": "downloads", "incompat": false}})]);
    assert_eq!(ok["ok"], true, "{ok}");
    assert_eq!(t.app.ctx.config.get()["session"]["query"], "sodium");
    let again = vx_core::config::ConfigStore::new(t.app.ctx.paths.config_file());
    again.load();
    assert_eq!(again.get()["session"]["scroll"], 340); // it survives a restart
    let many: serde_json::Map<String, Value> =
        (0..13).map(|i| (format!("k{i}"), json!(1))).collect();
    for bad in [
        json!({"route": "../../x"}),
        json!({"route": "javascript:alert(1)"}),
        json!({"scroll": -1}),
        json!({"scroll": "a"}),
        json!({"query": "x".repeat(101)}),
        json!({"instance": "../x"}),
        json!({"filters": {"a": {"nested": 1}}}),
        json!({"filters": many}),
        json!({"filters": {"a b": 1}}),
        json!("text"),
        Value::Null,
    ] {
        assert_eq!(
            t.call("save_session", vec![bad.clone()])["ok"],
            false,
            "{bad}"
        );
    }
    assert_eq!(t.app.ctx.config.get()["session"]["query"], "sodium"); // refused saves change nothing
}

#[test]
fn new_settings_have_safe_defaults_and_validate() {
    let t = t();
    let cfg = t.call("get_config", vec![])["data"].clone();
    assert!(cfg["launcher"]["start_on"] == "last" && cfg["launcher"]["prefetch"] == true);
    assert!(
        cfg["downloads"]["resume"] == "ask"
            && cfg["trash"] == json!({"keep_days": 7, "max_mb": 2048})
    );
    assert_eq!(
        t.call(
            "set_config",
            vec![
                json!({"trash": {"keep_days": 30, "max_mb": 4096}, "downloads": {"resume": "auto"}})
            ]
        )["ok"],
        true
    );
    for bad in [
        json!({"trash": {"keep_days": 0}}),
        json!({"trash": {"max_mb": 10}}),
        json!({"downloads": {"resume": "yes"}}),
        json!({"launcher": {"start_on": "somewhere"}}),
        json!({"trash": {"max_mb": 99999999}}),
    ] {
        assert_eq!(
            t.call("set_config", vec![bad.clone()])["ok"],
            false,
            "{bad}"
        );
    }
}

#[test]
fn trash_methods_and_undo_a_screenshot() {
    let t = t();
    let made = t.call(
        "create_instance",
        vec![json!({"name": "T", "mc_version": "1.21.1"})],
    );
    let id = made["data"]["id"].as_str().unwrap().to_string();
    let shots = t
        .app
        .launch
        .instances
        .game_dir(&id)
        .unwrap()
        .join("screenshots");
    std::fs::create_dir_all(&shots).unwrap();
    std::fs::write(shots.join("a.png"), png(16, 9)).unwrap();
    let shot = t.call("list_screenshots", vec![json!(id)])["data"][0]["id"].clone();
    let res = t.call("delete_screenshot", vec![json!(id), shot.clone()]);
    assert!(res["ok"] == true && !shots.join("a.png").exists(), "{res}");
    let listed = t.call("list_trash", vec![])["data"].clone();
    assert!(listed["items"][0]["label"] == "a.png" && listed["stats"]["count"] == 1);
    assert_eq!(
        t.call("restore_trash", vec![res["data"][0].clone()])["ok"],
        true
    );
    assert!(shots.join("a.png").is_file());
    let again = t.call("delete_screenshot", vec![json!(id), shot])["data"].clone();
    assert_eq!(t.call("purge_trash", vec![again[0].clone()])["ok"], true);
    assert!(
        !shots.join("a.png").exists() && t.call("list_trash", vec![])["data"]["items"] == json!([])
    );
    assert!(
        t.call("restore_trash", vec![json!("../nope")])["ok"] == false
            && t.call("purge_trash", vec![json!(5)])["ok"] == false
    );
}

#[test]
fn delete_instance_goes_to_the_trash_unless_permanent() {
    let t = t();
    let one = t.call(
        "create_instance",
        vec![json!({"name": "One", "mc_version": "1.21.1"})],
    )["data"]["id"]
        .clone();
    let info = t.call("instance_delete_info", vec![one.clone()])["data"].clone();
    assert!(info["needs_confirm"] == true && info["fits"] == true);
    let out = t.call("delete_instance", vec![one.clone()])["data"].clone();
    assert!(
        out["mode"] == "trash"
            && t.call("list_trash", vec![])["data"]["items"][0]["kind"] == "instance"
    );
    assert!(
        t.call("restore_trash", vec![out["trash_id"].clone()])["ok"] == true
            && t.call("get_instance", vec![one.clone()])["ok"] == true
    );
    assert_eq!(
        t.call("delete_instance", vec![one.clone(), json!("permanent")])["data"]["trash_id"],
        ""
    );
    assert_eq!(
        t.call("delete_instance", vec![one, json!("shred")])["ok"],
        false
    );
}

#[test]
fn downloads_methods_on_an_empty_queue() {
    let t = t();
    assert_eq!(
        t.call("list_downloads", vec![])["data"],
        json!({"groups": [], "resumable": 0, "policy": "ask"})
    );
    assert_eq!(t.call("resume_downloads", vec![])["data"], Value::Null);
    assert!(
        t.call("resume_downloads", vec![json!("nope")])["ok"] == false
            && t.call("pause_download", vec![json!("nope")])["ok"] == false
    );
    assert_eq!(t.call("dismiss_downloads", vec![json!("nope")])["ok"], true);
}

#[test]
fn prefetch_bridge_validates() {
    let t = t();
    t.call("set_config", vec![json!({"launcher": {"prefetch": false}})]); // never touch the real network from tests
    assert_eq!(
        t.call(
            "prefetch",
            vec![
                json!("discover"),
                json!({"source": "modrinth", "project_id": "AAA", "kind": "mod"})
            ]
        )["data"],
        json!({"state": "skipped", "reason": "off"})
    );
    for bad in [
        vec![json!("download"), json!({})],
        vec![json!("instance"), json!({"id": "../x"})],
        vec![json!("discover"), json!("x")],
    ] {
        assert_eq!(t.call("prefetch", bad.clone())["ok"], false, "{bad:?}");
    }
    assert_eq!(
        t.call(
            "cancel_prefetch",
            vec![json!("discover"), json!({"bad": 1})]
        )["data"],
        false
    );
}

#[test]
fn integrations_report_the_taskbar_backend() {
    let t = t();
    let tb = t.call("get_integrations", vec![])["data"]["taskbar"].clone();
    let mut keys: Vec<&str> = tb.as_object().unwrap().keys().map(String::as_str).collect();
    keys.sort();
    assert_eq!(keys, ["active", "backend", "fraction", "state"]);
}

// ---------- test_hero_backend ----------
#[test]
fn new_settings_exist_with_safe_defaults_hero() {
    let ui = &vx_core::config::DEFAULTS["ui"];
    for k in ["splash", "lite", "reduced_motion"] {
        assert!(ui.get(k).is_some(), "{k}");
    }
    for k in [
        "hero",
        "hero_skin",
        "sound",
        "sound_volume",
        "hero_particles",
    ] {
        assert!(ui.get(k).is_none(), "{k}");
    }
    assert!(ui["splash"] == true && ui["lite"] == false && ui["reduced_motion"] == false);
}

#[test]
fn startup_timings_are_cleaned_and_capped() {
    use vx_home::startup_log::{clean, record, KEEP};
    let c = clean(
        &json!({"first_paint": 80.26, "interactive": -5, "splash_ms": "x", "kind": "warm", "evil": 1, "splash": true}),
    );
    assert_eq!(
        Value::Object(c),
        json!({"first_paint": 80.3, "kind": "warm", "splash": true})
    );
    assert!(clean(&json!("junk")).is_empty() && clean(&json!({"first_paint": true})).is_empty());
    let d = tempfile::tempdir().unwrap();
    let path = d.path().join("startup.json");
    for i in 0..30 {
        record(&path, &json!({"first_paint": i}));
    }
    let rows: Vec<Value> = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
    assert_eq!(rows.len(), KEEP);
    assert_eq!(record(&path, &json!({"nope": 1})), json!({}));
}

// ---------- test_notifications (the parts that need the whole app) ----------
#[test]
fn a_crash_becomes_a_notification_with_the_analyzers_summary() {
    let t = t();
    let id = t.call(
        "create_instance",
        vec![json!({"name": "T", "mc_version": "1.21.1"})],
    )["data"]["id"]
        .as_str()
        .unwrap()
        .to_string();
    let rec = t
        .app
        .launch
        .launcher
        .recorder
        .get()
        .expect("the exit recorder is wired")
        .clone();
    let lines = vec![
        "Suspected Mods: Bad Mod (bad)".to_string(),
        "java.lang.IllegalStateException: boom".to_string(),
    ];
    let now = vx_core::now();
    rec(&id, now - 5.0, 1, true, lines);
    let item = t.app.content.notifications.view()["items"][0].clone();
    assert!(
        item["kind"] == "crash"
            && item["title"] == "T crashed"
            && item["body"].as_str().unwrap().contains("Likely: bad"),
        "{item}"
    );
    assert_eq!(
        item["action"],
        json!({"type": "analyze", "instance_id": id})
    );
    rec(&id, now - 5.0, 1, true, vec!["x".into()]); // still unread: no pile-up
    assert_eq!(
        t.app.content.notifications.view()["items"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    rec(&id, now - 120.0, 0, false, vec![]); // a clean run says nothing
    assert_eq!(
        t.app.content.notifications.view()["items"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
}

#[test]
fn missing_game_files_suggest_a_repair_once() {
    let t = t();
    let id = t.call(
        "create_instance",
        vec![json!({"name": "T", "mc_version": "1.21.1"})],
    )["data"]["id"]
        .as_str()
        .unwrap()
        .to_string();
    let finding = json!({"title": "3 game files missing or damaged"});
    for _ in 0..2 {
        (t.app.health.on_repair.lock().unwrap().as_ref().unwrap())(&id, "T", &finding);
    }
    let items = t.app.content.notifications.view()["items"].clone();
    assert!(items.as_array().unwrap().len() == 1 && items[0]["kind"] == "repair");
    assert_eq!(
        items[0]["action"],
        json!({"type": "repair", "instance_id": id})
    );
}

#[test]
fn the_bridge_lists_reads_and_clears() {
    let t = t();
    let n = &t.app.content.notifications;
    let note = n
        .add(
            "update",
            "VortexMC 9 is available",
            "",
            vx_content::notifications::Add {
                key: "update:9",
                once: true,
                ..Default::default()
            },
        )
        .unwrap();
    assert_eq!(t.call("list_notifications", vec![])["data"]["unread"], 1);
    assert_eq!(
        t.call("mark_notification_read", vec![note["id"].clone()])["data"]["unread"],
        0
    );
    assert_eq!(
        t.call("mark_notification_read", vec![json!("")])["ok"],
        false
    );
    n.add("download", "two", "", Default::default());
    assert_eq!(
        t.call("mark_all_notifications_read", vec![])["data"]["unread"],
        0
    );
    assert_eq!(
        t.call("dismiss_notification", vec![note["id"].clone()])["data"]["items"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    assert_eq!(
        t.call("clear_notifications", vec![])["data"],
        json!({"items": [], "unread": 0})
    );
}

#[test]
fn unexpected_exception_becomes_internal_error() {
    let mut reg = vx_core::bridge::Registry::new();
    reg.add("get_config", |_| panic!("1 / 0"));
    let r = vx_shell::dispatch::dispatch(&reg, "get_config", vec![]);
    assert!(r["ok"] == false && r["error"]["code"] == "internal", "{r}");
}

#[test]
fn quick_play_needs_the_versions_own_support_flag() {
    use vx_content::quickplay::supported;
    assert!(supported(
        &json!({"arguments": {"game": [{"rules": [{"features": {"has_quick_plays_support": true}}], "value": ["--quickPlayPath", "${quickPlayPath}"]}]}})
    ));
    assert!(!supported(
        &json!({"arguments": {"game": ["--username", "x"]}})
    ));
    assert!(!supported(&json!({})) && !supported(&Value::Null));
}
