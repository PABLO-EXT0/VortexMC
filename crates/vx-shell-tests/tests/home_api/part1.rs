// Ports of test_onboarding.py, test_home_media.py (backend), test_api.py, test_feel_api.py, test_hero_backend.py and the
// bridge half of test_notifications.py. Each test builds its own app on its own data folder; nothing reaches a network.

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
    let ctx = AppContext::create(Some(home.clone())).unwrap();
    seed_version_list(&ctx);
    let app = vx_shell::app::App::build(ctx);
    T { _d: d, home, app }
}

/// A fresh local copy of Mojang's version list, so create_instance never reaches piston-meta.mojang.com.
fn seed_version_list(ctx: &AppContext) {
    let cache = ctx.paths.cache_dir();
    std::fs::create_dir_all(&cache).unwrap();
    let list = json!({"latest": {}, "versions": [
        {"id": "1.21.1", "type": "release", "url": "https://piston-meta.mojang.com/v1/packages/a/1.21.1.json", "sha1": "a"}
    ]});
    std::fs::write(cache.join("version_manifest_v2.json"), list.to_string()).unwrap();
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
fn migration_drops_old_look_keys_and_adds_the_minimal_appearance_defaults() {
    let d = tempfile::tempdir().unwrap();
    let path = d.path().join("config.json");
    std::fs::write(
        &path,
        json!({"version": 4, "ui": {"theme": "light", "accent": "#123456", "backdrop": "image", "bg_image": "a.png", "splash": false}})
            .to_string(),
    )
    .unwrap();
    let c = vx_core::config::ConfigStore::new(&path);
    c.load();
    assert_eq!(c.get()["version"], vx_core::config::CONFIG_VERSION);
    let ui = c.get()["ui"].clone();
    assert_eq!(ui["splash"], false);
    for k in ["theme", "accent", "backdrop", "bg_image"] {
        assert!(ui.get(k).is_none(), "{k}");
    }
    assert_eq!(c.get()["appearance"]["wallpaper"], "lakeside");
    assert_eq!(c.get()["appearance"]["glass"], 72);
    assert!(c.warnings().is_empty(), "{:?}", c.warnings());
}

#[test]
fn reset_look_puts_back_the_look_and_keeps_the_wallpaper() {
    let t = t();
    let set = t.call(
        "set_config",
        vec![json!({"appearance":{"wallpaper":"windmill-dusk","glass":30,"blur":"high",
            "wallpaper_dimming":60,"accent":"#123456","wallpaper_match_accent":false,
            "theme":"midnight","theme_name":"Midnight","reduce_transparency":true,"font":"system"}})],
    );
    assert_eq!(set["ok"], true, "{set}");
    let reset = t.call("reset_appearance", vec![]);
    assert_eq!(reset["ok"], true, "{reset}");
    let got = t.call("get_config", vec![]);
    let ap = &got["data"]["appearance"];
    assert_eq!(ap["glass"], 72);
    assert_eq!(ap["blur"], "medium");
    assert_eq!(ap["wallpaper_dimming"], 0);
    assert_eq!(ap["accent"], vx_core::config::DEFAULT_ACCENT);
    assert_eq!(ap["wallpaper_match_accent"], true);
    assert_eq!(ap["theme"], "custom");
    assert_eq!(ap["reduce_transparency"], false);
    // Not part of "Reset look": the wallpaper and the font stay as they were.
    assert_eq!(ap["wallpaper"], "windmill-dusk");
    assert_eq!(ap["font"], "system");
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
        t.call(
            "set_config",
            vec![json!({"ui": {"instances_view": "list"}})]
        )["data"]["ui"]["instances_view"],
        "list"
    );
    for patch in [
        json!({"ui": {"instances_view": "nope"}}),
        json!({"ui": {"theme": "light"}}), // appearance keys now live under appearance.*
    ] {
        let bad = t.call("set_config", vec![patch]);
        assert!(bad["ok"] == false && bad["error"]["code"] == "validation");
    }
    assert_eq!(
        t.call("set_config", vec![json!("notadict")])["error"]["code"],
        "validation"
    );
}
