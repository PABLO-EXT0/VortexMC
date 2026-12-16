//! Ports of test_onboarding.py, test_home_media.py (backend), test_api.py, test_feel_api.py, test_hero_backend.py and the
//! bridge half of test_notifications.py. Each test builds its own app on its own data folder; nothing reaches a network.

use base64::Engine;
use serde_json::{json, Value};
use std::sync::Arc;
use vx_core::context::AppContext;

fn png(w: u32, h: u32) -> Vec<u8> {
    fn chunk(kind: &[u8], data: &[u8]) -> Vec<u8> {
        let mut c = (data.len() as u32).to_be_bytes().to_vec();
        let mut body = kind.to_vec();
        body.extend_from_slice(data);
        c.extend_from_slice(&body);
        c.extend_from_slice(&crc(&body).to_be_bytes());
        c
    }
    fn crc(d: &[u8]) -> u32 {
        let mut c = 0xffff_ffffu32;
        for b in d {
            c ^= u32::from(*b);
            for _ in 0..8 {
                c = if c & 1 == 1 {
                    (c >> 1) ^ 0xedb8_8320
                } else {
                    c >> 1
                };
            }
        }
        !c
    }
    let mut head = w.to_be_bytes().to_vec();
    head.extend_from_slice(&h.to_be_bytes());
    head.extend_from_slice(&[8, 6, 0, 0, 0]);
    let mut raw = vec![];
    for _ in 0..h {
        raw.push(0);
        raw.extend(std::iter::repeat_n(0u8, (w * 4) as usize));
    }
    let mut z = flate2_free_zlib(&raw);
    let mut out = b"\x89PNG\r\n\x1a\n".to_vec();
    out.extend(chunk(b"IHDR", &head));
    out.extend(chunk(b"IDAT", &z));
    out.extend(chunk(b"IEND", b""));
    z.clear();
    out
}

/// zlib "stored" blocks: no compression library needed for a picture of zeros.
fn flate2_free_zlib(raw: &[u8]) -> Vec<u8> {
    let mut out = vec![0x78, 0x01];
    let mut chunks = raw.chunks(65535).peekable();
    if raw.is_empty() {
        out.extend([1, 0, 0, 0xff, 0xff]);
    }
    while let Some(c) = chunks.next() {
        out.push(u8::from(chunks.peek().is_none()));
        out.extend((c.len() as u16).to_le_bytes());
        out.extend((!(c.len() as u16)).to_le_bytes());
        out.extend(c);
    }
    let (mut a, mut b) = (1u32, 0u32);
    for x in raw {
        a = (a + u32::from(*x)) % 65521;
        b = (b + a) % 65521;
    }
    out.extend(((b << 16) | a).to_be_bytes());
    out
}

fn b64(d: &[u8]) -> String {
    base64::engine::general_purpose::STANDARD.encode(d)
}

struct T {
    _d: tempfile::TempDir,
    home: std::path::PathBuf,
    app: vx_shell::app::App,
}

fn env() {
    std::env::set_var("VORTEX_MS_LOGIN", "0");
    std::env::set_var("VORTEXMC_TOKEN_STORE", "memory");
    std::env::set_var("VORTEX_UPDATE_REPO", "");
    std::env::set_var("VORTEX_UPDATE_KEY", "");
}

fn t() -> T {
    env();
    let d = tempfile::tempdir().unwrap();
    let home = d.path().join("home");
    let app = vx_shell::app::App::build(AppContext::create(Some(home.clone())).unwrap());
    T { _d: d, home, app }
}

impl T {
    fn call(&self, m: &str, a: Vec<Value>) -> Value {
        vx_shell::dispatch::dispatch(&self.app.registry, m, a)
    }
    fn reopen(&self) -> vx_shell::app::App {
        vx_shell::app::App::build(AppContext::create(Some(self.home.clone())).unwrap())
    }
}

fn ob(ctx: &Arc<AppContext>, has_data: bool) -> vx_home::onboarding::Onboarding {
    vx_home::onboarding::Onboarding {
        ctx: ctx.clone(),
        has_data: Box::new(move || has_data),
    }
}

// ---------- test_onboarding ----------
#[test]
fn a_new_install_shows_the_welcome() {
    let t = t();
    let v = ob(&t.app.ctx, false).view().unwrap();
    assert!(v["state"] == "new" && v["step"] == "welcome" && v["show"] == true);
    assert!(v["steps"][0] == "welcome" && v["steps"][6] == "done");
}

#[test]
fn progress_survives_a_restart_and_resumes_at_the_same_step() {
    let t = t();
    ob(&t.app.ctx, false).set_step("folder").unwrap();
    let second = t.reopen(); // the launcher was closed and opened again
    let v = ob(&second.ctx, false).view().unwrap();
    assert_eq!(
        (&v["state"], &v["step"], &v["show"]),
        (&json!("running"), &json!("folder"), &json!(true))
    );
}

#[test]
fn finishing_is_remembered_and_never_shows_again() {
    let t = t();
    ob(&t.app.ctx, false).set_step("profile").unwrap();
    assert_eq!(ob(&t.app.ctx, false).finish(false).unwrap()["show"], false);
    let again = ob(&t.reopen().ctx, false).view().unwrap();
    assert_eq!(
        (&again["state"], &again["show"], &again["skipped"]),
        (&json!("done"), &json!(false), &json!(false))
    );
}

#[test]
fn skipping_counts_as_finished_but_is_marked() {
    let t = t();
    let v = ob(&t.app.ctx, false).finish(true).unwrap();
    assert!(v["show"] == false && v["skipped"] == true);
}

#[test]
fn it_can_be_run_again_from_settings() {
    let t = t();
    let o = ob(&t.app.ctx, false);
    o.finish(false).unwrap();
    let v = o.restart().unwrap();
    assert_eq!(
        (&v["state"], &v["step"], &v["show"]),
        (&json!("running"), &json!("welcome"), &json!(true))
    );
}

#[test]
fn unknown_steps_are_refused() {
    let t = t();
    assert_eq!(
        ob(&t.app.ctx, false)
            .set_step("../../etc")
            .unwrap_err()
            .code,
        "validation"
    );
    assert_eq!(ob(&t.app.ctx, false).view().unwrap()["state"], "new");
}

#[test]
fn someone_with_instances_or_accounts_is_never_welcomed() {
    let t = t();
    let v = ob(&t.app.ctx, true).view().unwrap();
    assert_eq!(
        (&v["state"], &v["show"], &v["skipped"]),
        (&json!("done"), &json!(false), &json!(true))
    );
    assert_eq!(ob(&t.app.ctx, false).view().unwrap()["show"], false); // and it stays that way once has_data is false again
}

#[test]
fn a_failing_data_check_does_not_trap_anyone_in_the_wizard() {
    let t = t();
    let o = vx_home::onboarding::Onboarding {
        ctx: t.app.ctx.clone(),
        has_data: Box::new(|| panic!("unreadable")),
    };
    assert_eq!(o.view().unwrap()["show"], false);
}

#[test]
fn a_hand_edited_config_falls_back_to_a_safe_state() {
    env();
    let d = tempfile::tempdir().unwrap();
    let home = d.path().join("home");
    std::fs::create_dir_all(&home).unwrap();
    std::fs::write(
        home.join("config.json"),
        r#"{"onboarding": {"state": "<b>", "step": 7, "skipped": "x"}}"#,
    )
    .unwrap();
    let ctx = AppContext::create(Some(home)).unwrap();
    let v = ob(&ctx, false).view().unwrap();
    assert!(["new", "running", "done"].contains(&v["state"].as_str().unwrap()));
    assert!(v["steps"].as_array().unwrap().contains(&v["step"]));
}

#[test]
fn the_bridge_walks_the_whole_flow() {
    let t = t();
    assert_eq!(t.call("get_onboarding", vec![])["data"]["show"], true);
    assert_eq!(
        t.call("set_onboarding_step", vec![json!("look")])["data"]["step"],
        "look"
    );
    assert_eq!(
        t.call("set_onboarding_step", vec![json!("nope")])["ok"],
        false
    );
    assert_eq!(
        t.call("finish_onboarding", vec![json!(true)])["data"]["skipped"],
        true
    );
    assert_eq!(
        t.call("finish_onboarding", vec![json!("yes")])["data"]["skipped"],
        false
    ); // only a real true skips
    assert_eq!(
        t.call("restart_onboarding", vec![])["data"]["step"],
        "welcome"
    );
}

#[test]
fn a_copy_that_already_has_an_instance_counts_as_set_up() {
    let t = t();
    let r = t.call(
        "create_instance",
        vec![json!({"name": "Old", "mc_version": "1.21.1"})],
    );
    assert_eq!(r["ok"], true, "{r}");
    let v = t.call("get_onboarding", vec![])["data"].clone();
    assert!(v["state"] == "done" && v["show"] == false);
}

// ---------- test_home_media (backend) ----------
#[test]
fn metadata_is_stripped_and_pixels_stay() {
    let chunk = |kind: &[u8], data: &[u8]| -> Vec<u8> {
        // reuse the picture builder's framing by splicing a text chunk before IDAT
        let mut c = (data.len() as u32).to_be_bytes().to_vec();
        c.extend_from_slice(kind);
        c.extend_from_slice(data);
        c.extend_from_slice(&[0, 0, 0, 0]);
        c
    };
    let clean = png(64, 64);
    let at = clean.windows(4).position(|w| w == b"IDAT").unwrap() - 4;
    let mut dirty = clean[..at].to_vec();
    dirty.extend(chunk(b"tEXt", b"Author\0someone"));
    dirty.extend(chunk(b"eXIf", b"gps"));
    dirty.extend_from_slice(&clean[at..]);
    let out = vx_core::imagecheck::strip_metadata(&dirty).unwrap();
    assert!(!out.windows(4).any(|w| w == b"tEXt" || w == b"eXIf"));
    assert_eq!(out, clean);
    assert!(vx_core::imagecheck::strip_metadata(b"not a picture").is_none());
    assert!(vx_core::imagecheck::strip_metadata(&clean[..clean.len() - 20]).is_none());
}

#[test]
fn skin_files_are_checked_from_their_bytes() {
    let d = tempfile::tempdir().unwrap();
    let cases: Vec<(&str, Vec<u8>, bool)> = vec![
        ("skin", png(64, 64), true),
        ("skin", png(64, 32), true),
        ("skin", png(32, 32), false),
        ("cape", png(64, 32), true),
        ("cape", png(64, 64), false),
        ("flat", png(300, 500), true),
        ("flat", png(3000, 10), false),
        ("skin", [b"GIF89a".as_slice(), &[0u8; 40]].concat(), false),
        ("nope", png(64, 64), false),
    ];
    for (kind, data, ok) in cases {
        let r = vx_home::home_media::save_skin_file(d.path(), kind, &json!(b64(&data)));
        if ok {
            let name = r.unwrap();
            assert!(
                d.path().join(&name).is_file() && name.ends_with(".png") && name.len() == 20,
                "{kind}"
            );
        } else {
            assert_eq!(r.unwrap_err().code, "validation", "{kind}");
        }
    }
}

#[test]
fn skin_size_cap_and_damaged_base64() {
    let d = tempfile::tempdir().unwrap();
    assert!(vx_home::home_media::save_skin_file(
        d.path(),
        "skin",
        &json!("A".repeat(2 * 1024 * 1024))
    )
    .is_err());
    assert!(
        vx_home::home_media::save_skin_file(d.path(), "skin", &json!("@@@not base64@@@")).is_err()
    );
}

#[test]
fn custom_skin_through_the_bridge_points_the_setting_at_the_file_and_clears_it() {
    let t = t();
    let r = t.call(
        "set_custom_skin",
        vec![json!("skin"), json!(b64(&png(64, 64)))],
    );
    let name = r["data"]["ui"]["skin_file"].as_str().unwrap().to_string();
    assert!(t.app.ctx.paths.backgrounds_dir().join(&name).is_file());
    assert_eq!(
        t.call(
            "set_custom_skin",
            vec![json!("nope"), json!(b64(&png(64, 64)))]
        )["ok"],
        false
    );
    assert_eq!(
        t.call("clear_custom_skin", vec![json!("skin")])["data"]["ui"]["skin_file"],
        ""
    );
    assert!(!t.app.ctx.paths.backgrounds_dir().join(&name).exists()); // unreferenced files are tidied away
    assert_eq!(
        t.call("clear_custom_skin", vec![json!("nope")])["ok"],
        false
    );
}

#[test]
fn stats_add_up_and_survive_a_bad_instance() {
    let mods = |i: &Value| if i["id"] == "b" { None } else { Some(3) };
    let rows = [
        json!({"id": "a", "playtime_s": 100, "sessions": 2}),
        json!({"id": "b", "playtime_s": null}),
    ];
    assert_eq!(
        vx_home::home_media::home_stats(&rows, &mods),
        json!({"playtime_s": 100, "instances": 2, "launches": 2, "mods": 3})
    );
    let t = t();
    assert_eq!(
        t.call("get_home_stats", vec![])["data"],
        json!({"playtime_s": 0, "instances": 0, "launches": 0, "mods": 0, "recent_play": []})
    );
}

#[test]
fn settings_rules_refuse_urls_and_css() {
    use vx_core::config::rules::{check_values, PRESET_RULES};
    for bad in [
        json!({"skin_file": "https://x.test/a.png"}),
        json!({"skin_source": "web"}),
        json!({"bg_blur": 99}),
        json!({"bg_image": "../up.png"}),
    ] {
        assert!(check_values(&bad, PRESET_RULES).is_err(), "{bad}");
    }
}

#[test]
fn community_link_is_https_only() {
    let t = t();
    for bad in ["http://x.test", "javascript:alert(1)", "https://x.test/<b>"] {
        assert!(t
            .app
            .ctx
            .config
            .update(&json!({"ui": {"community_url": "https://ok.test/a"}}))
            .is_ok());
        assert!(
            t.app
                .ctx
                .config
                .update(&json!({"ui": {"community_url": bad}}))
                .is_err(),
            "{bad}"
        );
    }
}

#[test]
fn migration_keeps_the_players_look() {
    let raw = json!({"version": 4, "ui": {"theme": "light", "accent": "#123456", "backdrop": "image", "bg_image": "a.png"}});
    let out = vx_core::config::migrate::migrate(raw.as_object().unwrap()).unwrap();
    // the picture stays; the old Home picture choice (backdrop) is retired: there is one static backdrop now
    assert_eq!(out["version"], vx_core::config::CONFIG_VERSION);
    assert_eq!(out["version"], 7);
    assert_eq!(
        out["ui"],
        json!({"theme": "light", "accent": "#123456", "bg_image": "a.png"})
    );
}

// ---------- test_api ----------
#[test]
fn every_method_returns_envelope() {
    let t = t();
    for (name, args) in [
        ("app_info", vec![]),
        ("get_config", vec![]),
        ("get_paths", vec![]),
        ("list_tasks", vec![]),
        ("get_log_tail", vec![json!(5)]),
        ("report_ui_error", vec![json!("x"), json!("y")]),
    ] {
        let r = t.call(name, args);
        assert_eq!(r["ok"], true, "{name}: {r}");
    }
}

#[test]
fn app_info_has_no_secret_values() {
    std::env::set_var(
        "CURSEFORGE_PROXY_URL",
        "https://super-secret-value.example.org",
    );
    let t = t();
    let info = t.call("app_info", vec![])["data"].clone();
    assert_eq!(info["configured"]["curseforge_proxy_url"], true);
    assert!(!info.to_string().contains("super-secret-value"));
    std::env::remove_var("CURSEFORGE_PROXY_URL");
}

#[test]
fn unset_instance_warning_reminder_keeps_the_legacy_config_shape() {
    let t = t();
    let ui = t.call("get_config", vec![])["data"]["ui"].clone();
    assert!(ui.get("instance_notice_key").is_none());
    assert!(ui.get("instance_notice_until").is_none());

    let saved = t.call(
        "set_config",
        vec![json!({"ui": {
            "instance_notice_key": 17,
            "instance_notice_until": 2_000_000_000,
        }})],
    );
    assert_eq!(saved["ok"], true);
    assert_eq!(saved["data"]["ui"]["instance_notice_key"], 17);

    let config = vx_core::config::ConfigStore::new(&t.app.ctx.config.path);
    config.load();
    assert_eq!(config.get()["ui"]["instance_notice_key"], 17);
    assert_eq!(config.get()["ui"]["instance_notice_until"], 2_000_000_000);
    let reset = t.call("reset_appearance", vec![])["data"]["ui"].clone();
    assert_eq!(reset["instance_notice_until"], 2_000_000_000);
    let cleared = t.call(
        "set_config",
        vec![json!({"ui": {"instance_notice_until": 0}})],
    );
    assert!(cleared["data"]["ui"].get("instance_notice_key").is_none());
    assert!(cleared["data"]["ui"].get("instance_notice_until").is_none());
    config.load();
    assert!(config.get()["ui"].get("instance_notice_until").is_none());
}

#[test]
fn set_config_roundtrip_and_errors() {
    let t = t();
    assert_eq!(
        t.call("set_config", vec![json!({"ui": {"theme": "light"}})])["data"]["ui"]["theme"],
        "light"
    );
    let bad = t.call("set_config", vec![json!({"ui": {"theme": "nope"}})]);
    assert!(bad["ok"] == false && bad["error"]["code"] == "validation");
    assert_eq!(
        t.call("set_config", vec![json!("notadict")])["error"]["code"],
        "validation"
    );
}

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
    for k in [
        "splash",
        "lite",
        "hero",
        "hero_skin",
        "sound",
        "sound_volume",
    ] {
        assert!(ui.get(k).is_some(), "{k}");
    }
    for k in [
        "hero_particles",
        "hero_parallax",
        "hero_cycle",
        "hero_tint",
        "hero_accent_app",
    ] {
        assert!(ui.get(k).is_none(), "{k}");
    }
    assert!(ui["sound"] == false && ui["lite"] == false); // sound off by default
}

#[test]
fn boot_query_splash_rules() {
    use vx_shell::boot::boot_query;
    assert!(boot_query(&json!({}), true).contains("splash=1"));
    assert!(boot_query(&json!({"splash": false}), false).contains("splash=0")); // the player turned it off
    assert!(boot_query(&json!({"lite": true}), false).contains("splash=0")); // Lite never shows it
    assert!(boot_query(&json!({}), false).contains("splash=0")); // CLI and deep-link starts
    assert!(boot_query(&json!({"lite": true}), false).contains("lite=1"));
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
