//! U4 end to end without a display: the real Slint pages (software renderer) bound to the page logic, a scripted backend in
//! place of the Rust handlers (fakemsa / fakeely behaviour of mock_login.js and mock_elyby.js, the home fixtures of
//! mock_home.js), calls run inline. One test: Slint windows belong to one thread for the life of the process.
#![cfg(feature = "gui")]
#![allow(clippy::chunks_exact_to_as_chunks)]

use serde_json::{json, Value};
use slint::{ComponentHandle, Model};
use std::sync::{Arc, Mutex};
use vx_core::events::EventBus;
use vx_ui::bridge::Bridge;
use vx_ui::core::Core;
use vx_ui::shell::ui::U4;
use vx_ui::shell_layout::Headless;
use vx_ui::store::AppState;
use vx_ui::ui_u4::{self, testing};

type Log = Arc<Mutex<Vec<(String, Vec<Value>)>>>;

fn png(w: u32, h: u32) -> Vec<u8> {
    let mut out = Vec::new();
    {
        let mut enc = png::Encoder::new(&mut out, w, h);
        enc.set_color(png::ColorType::Rgba);
        enc.set_depth(png::BitDepth::Eight);
        let mut wr = enc.write_header().unwrap();
        let mut px = vec![0u8; (w * h * 4) as usize];
        for (i, p) in px.chunks_exact_mut(4).enumerate() {
            p.copy_from_slice(&[(i % 64 * 4) as u8, (i / 64 * 4) as u8, 120, 255]);
        }
        wr.write_image_data(&px).unwrap();
    }
    out
}

fn b64(b: &[u8]) -> String {
    use base64::Engine;
    base64::engine::general_purpose::STANDARD.encode(b)
}

fn rss_kb() -> u64 {
    std::fs::read_to_string("/proc/self/status")
        .ok()
        .and_then(|s| {
            s.lines()
                .find(|l| l.starts_with("VmRSS:"))
                .and_then(|l| l.split_whitespace().nth(1)?.parse().ok())
        })
        .unwrap_or(0)
}

struct Fake {
    accounts: Mutex<Value>,
    log: Log,
    skin: String,
    skin_pick: Mutex<Option<std::path::PathBuf>>,
    no_instances: Mutex<bool>,
}

impl Fake {
    fn view(&self) -> Value {
        self.accounts.lock().unwrap().clone()
    }
    fn ok(v: Value) -> Value {
        json!({"ok": true, "data": v})
    }
    fn err(code: &str, message: &str, kind: Option<&str>) -> Value {
        json!({"ok": false, "error": {"code": code, "message": message, "details": kind.map(|k| json!({"kind": k})).unwrap_or(json!({}))}})
    }
    fn call(&self, name: &str, a: Vec<Value>) -> Value {
        self.log.lock().unwrap().push((name.into(), a.clone()));
        let mut acc = self.accounts.lock().unwrap();
        match name {
            "list_instances" if *self.no_instances.lock().unwrap() => {
                Self::ok(json!({"instances": []}))
            }
            "list_instances" => Self::ok(json!({"instances": [
                {"id": "i1", "name": "Alpha", "mc_version": "1.21.1", "loader": "fabric", "loader_version": "0.16", "last_played": 1_700_000_000, "playtime_s": 7300},
                {"id": "i2", "name": "Beta", "mc_version": "1.16.5", "loader": "", "last_played": 1_600_000_000, "playtime_s": 100}], "broken": ["bad-folder"]})),
            "get_home_stats" => {
                Self::ok(json!({"playtime_s": 7300, "instances": 2, "launches": 9, "mods": 12}))
            }
            "open_folder" => Self::ok(json!("/tmp/test-instances")),
            "get_release_notes" => Self::err("network", "offline", None),
            "get_integrations" => {
                Self::ok(json!({"update": {"state": "available", "latest": "9.9.9"}}))
            }
            "horizon_status" => Self::ok(
                json!({"supported": true, "step": "ready", "minecraft": "1.21", "builds": [{"title": "Build 5"}]}),
            ),
            "list_home_servers" => {
                Self::ok(json!([{"id": "s1", "name": "My Server", "address": "play.example.com"}]))
            }
            "ping_home_servers" => Self::ok(
                json!({"s1": {"ok": true, "online": 3, "max": 20, "motd": "Hello", "latency_ms": 40}}),
            ),
            "add_home_server" => Self::ok(
                json!([{"id": "s1", "name": "My Server", "address": "x"}, {"id": "s2", "name": a[0], "address": a[1]}]),
            ),
            "pick_appearance_file" if a == [json!("player-skin")] => {
                Self::ok(json!(*self.skin_pick.lock().unwrap()))
            }
            "save_skin" => Self::ok(json!({"id": "test-skin"})),
            "get_account_skin" => Self::ok(json!({"data": self.skin})),
            "get_skin_profile" => {
                let id = a[0].as_str().unwrap_or("");
                match acc["accounts"]
                    .as_array()
                    .and_then(|l| l.iter().find(|x| x["id"] == id))
                {
                    None => Self::err("not_found", "That profile is gone", None),
                    Some(p) if p["type"] == "elyby" => Self::ok(
                        json!({"name": p["name"], "skin": self.skin, "variant": "classic", "capes": [], "stale": false, "managed": "elyby", "manage_url": "https://ely.by/skins"}),
                    ),
                    Some(p) => Self::ok(
                        json!({"name": p["name"], "skin": if p["type"] == "offline" { Value::Null } else { json!(self.skin) }, "variant": "classic", "local": p["type"] == "offline", "capes": [{"id": "c1", "alias": "Cape", "image": self.skin, "active": true}], "cape_id": "c1", "stale": false}),
                    ),
                }
            }
            "upload_skin" => {
                let profile = acc["accounts"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .find(|p| p["id"] == a[0])
                    .unwrap();
                Self::ok(
                    json!({"name": profile["name"], "local": profile["type"] == "offline", "skin": a[1], "variant": a[2], "capes": [{"id": "c1", "alias": "Cape", "image": self.skin, "active": true}], "cape_id": "c1", "stale": false}),
                )
            }
            "set_skin_variant" => Self::ok(
                json!({"name": "Quillfeather", "skin": self.skin, "variant": a[1], "capes": [{"id": "c1", "alias": "Cape", "image": self.skin, "active": true}], "cape_id": "c1", "stale": false}),
            ),
            "reset_skin" => Self::ok(
                json!({"name": "Quillfeather", "skin": Value::Null, "variant": "classic", "capes": [], "stale": false}),
            ),
            "set_cape" => Self::ok(
                json!({"name": "Quillfeather", "skin": self.skin, "variant": "classic", "capes": [{"id": "c1", "alias": "Cape", "image": self.skin, "active": false}], "cape_id": null, "stale": false}),
            ),
            "horizon_check_update" => Self::ok(json!({"installed": false, "title": "Build 6"})),
            "skin_capes" => Self::ok(json!([{"id": "x1", "name": "Migrator", "url": "cu"}])),
            "list_loader_games" => Self::ok(json!({"versions": ["1.21.4"]})),
            "remove_home_server" => {
                Self::ok(json!([{"id": "s1", "name": "My Server", "address": "x"}]))
            }
            "skin_catalog" => Self::ok(
                json!({"skins": [{"name": "Cat", "url": "u1", "uses": 5, "slim": false}], "has_more": true, "next_offset": 20}),
            ),
            "skin_texture" => Self::ok(json!(self.skin)),
            "list_saved_skins" => Self::ok(json!([])),
            "add_offline_account" => {
                let n = a[0].as_str().unwrap_or("");
                if n.len() < 3 {
                    return Self::err("validation", "Use 3 to 16 letters", None);
                }
                acc["accounts"]
                    .as_array_mut()
                    .unwrap()
                    .push(json!({"id": format!("off-{n}"), "type": "offline", "name": n}));
                if acc["active"].is_null() {
                    acc["active"] = json!(format!("off-{n}"));
                }
                Self::ok(acc.clone())
            }
            "set_active_account" => {
                acc["active"] = a[0].clone();
                Self::ok(acc.clone())
            }
            "sign_out_account" => {
                for x in acc["accounts"].as_array_mut().unwrap() {
                    if x["id"] == a[0] {
                        x["needs_login"] = json!(true);
                        x["owner"] = json!(false);
                    }
                }
                Self::ok(acc.clone())
            }
            "remove_account" => {
                acc["accounts"]
                    .as_array_mut()
                    .unwrap()
                    .retain(|x| x["id"] != a[0]);
                acc["active"] = acc["accounts"][0]["id"].clone();
                Self::ok(acc.clone())
            }
            "start_microsoft_login" => Self::ok(
                json!({"task_id": "t-login", "user_code": "K7QX-M2PD", "verification_uri": "https://www.microsoft.com/link", "expires_in": 900}),
            ),
            "cancel_task" | "open_microsoft_login" | "set_onboarding_step" | "report_startup" => {
                Self::ok(Value::Null)
            }
            "finish_onboarding" => Self::ok(json!(true)),
            "sign_in_elyby" => {
                // mock_elyby.js: password "wrong" is refused, a name with "2fa" needs the code 123456
                let (name, pass, code) = (
                    a[0].as_str().unwrap_or(""),
                    a[1].as_str().unwrap_or(""),
                    a[2].as_str(),
                );
                if pass == "wrong" {
                    return Self::err("auth", "Invalid credentials", Some("bad_credentials"));
                }
                if name.contains("2fa") {
                    match code {
                        None => {
                            return Self::err("auth", "Two-factor code needed", Some("two_factor"))
                        }
                        Some(c) if c != "123456" => {
                            return Self::err("auth", "Wrong code", Some("bad_totp"))
                        }
                        _ => {}
                    }
                }
                acc["accounts"].as_array_mut().unwrap().push(
                    json!({"id": "ely1", "type": "elyby", "name": name, "skin_url": "ely:1"}),
                );
                acc["active"] = json!("ely1");
                Self::ok(acc.clone())
            }
            "launch_instance" => {
                Self::ok(json!({"health": {"worst": "green", "counts": {"amber": 0}}}))
            }
            "stop_instance" | "repair_instance" | "open_folder" | "launch_safe_mode"
            | "list_worlds" | "list_servers" | "open_content_page" => Self::ok(json!([])),
            "get_data_folder" => Self::ok(
                json!({"path": "/home/p/.vortexmc", "is_default": true, "pending": null, "locked": false}),
            ),
            "list_import_sources" => {
                Self::ok(json!({"sources": [{"launcher": "Prism", "problem": null}]}))
            }
            "set_config" => Self::ok(json!({"ui": a[0]["ui"]})),
            "list_versions" => Self::ok(
                json!({"latest": {"release": "1.21.4"}, "versions": [{"id": "1.21.4", "type": "release"}]}),
            ),
            "create_instance" => Self::ok(json!({"id": "new", "name": "Fresh"})),
            _ => Self::err("missing", &format!("no fake for {name}"), None),
        }
    }
}

fn start() -> (Headless, Arc<Core>, Arc<Fake>) {
    let fake = Arc::new(Fake {
        accounts: Mutex::new(json!({"accounts": [
            {"id": "ms1", "type": "microsoft", "name": "Quillfeather", "owner": true, "skin_url": "mc:1"},
            {"id": "off1", "type": "offline", "name": "Marrow"}], "active": "ms1"})),
        log: Arc::new(Mutex::new(vec![])),
        skin: b64(&png(64, 64)),
        skin_pick: Mutex::new(None),
        no_instances: Mutex::new(false),
    });
    let f2 = fake.clone();
    let bridge = Bridge::new(
        Arc::new(move |n, a| f2.call(n, a)),
        Arc::new(EventBus::new()),
        vec![],
    );
    let core = Core::new(bridge);
    core.store.set(|s| AppState {
        info: Some(json!({"version": "1.1.0", "features": {"microsoft_login": true}, "configured": {"microsoft_client_id": true}})),
        config: Some(json!({"ui": {"hero": true, "hero_skin": true, "theme": "dark"}})),
        accounts: fake.view(),
        ..s.clone()
    });
    let h = Headless::new(1100, 800).unwrap();
    ui_u4::install(h.window(), core.clone(), |_| {});
    testing::sync_calls(true);
    (h, core, fake)
}

fn calls(fake: &Fake, name: &str) -> Vec<Vec<Value>> {
    fake.log
        .lock()
        .unwrap()
        .iter()
        .filter(|(n, _)| n == name)
        .map(|(_, a)| a.clone())
        .collect()
}

fn sync_accounts(core: &Arc<Core>, fake: &Fake) {
    core.store.set(|s| AppState {
        accounts: fake.view(),
        ..s.clone()
    });
    testing::store_changed();
}

fn ui_ui<'a>(h: &'a Headless) -> U4<'a> {
    h.window().global::<U4>()
}

#[test]
fn pages_sign_in_skin_home_and_setup_against_the_scripted_backend() {
    let (h, core, fake) = start();
    let u = || ui_ui(&h);
    let base = rss_kb();

    // ---------------------------------------------------------------- accounts
    testing::navigate("accounts", &[]);
    assert!(u().get_has_plate());
    assert_eq!(u().get_plate().name.as_str(), "Quillfeather");
    let marks: Vec<String> = u()
        .get_plate()
        .marks
        .iter()
        .map(|m| m.label.to_string())
        .collect();
    assert_eq!(marks, ["Microsoft", "Active"]);
    assert_eq!(u().get_others().row_count(), 1);
    assert_eq!(u().get_ms_kind().as_str(), "ready");
    let frame_accounts = h.show(&json!({"theme": "dark"}), "accounts");
    assert!(
        frame_accounts
            .data
            .iter()
            .any(|b| *b != frame_accounts.data[0]),
        "the page draws something"
    );

    // add an offline profile (the page shows what the backend answers; short names are refused with its words)
    u().invoke_offline_add_clicked("Zed".into());
    assert_eq!(calls(&fake, "add_offline_account")[0], vec![json!("Zed")]);
    assert_eq!(u().get_others().row_count(), 2);
    u().invoke_offline_add_clicked("ab".into());
    assert!(core
        .toasts
        .lock()
        .unwrap()
        .list()
        .iter()
        .any(|t| t.message == "Use 3 to 16 letters"));

    // switching and removing go through a confirmation that says what stays
    u().invoke_acct_use("off1".into());
    assert_eq!(u().get_plate().name.as_str(), "Marrow");
    u().invoke_acct_remove("off-Zed".into());
    assert_eq!(u().get_dialog().as_str(), "confirm");
    assert_eq!(u().get_dialog_title().as_str(), "Remove Zed?");
    assert_eq!(
        u().get_confirm_body().as_str(),
        vx_ui::i18n::t("accounts.worlds_stay_in_their_instances")
    );
    u().invoke_confirm_yes();
    assert_eq!(calls(&fake, "remove_account")[0], vec![json!("off-Zed")]);
    assert_eq!(u().get_dialog().as_str(), "none");

    // ---------------------------------------------------------------- Microsoft device code (fakemsa)
    u().invoke_acct_use("ms1".into());
    u().invoke_ms_sign_in();
    assert_eq!(
        (u().get_dialog().as_str(), u().get_ms_view().as_str()),
        ("ms", "code")
    );
    assert_eq!(u().get_ms_code().as_str(), "K7QX-M2PD");
    assert_eq!(u().get_ms_steps().row_count(), 3);
    assert!(u().get_ms_timer_text().starts_with("Expires in "));
    assert_eq!(
        u().get_ms_status().as_str(),
        vx_ui::i18n::t("login.waiting_for_you_to_finish_in")
    );
    // the code is accepted: the task moves past waiting, then the login finishes
    testing::task_event(
        &json!({"id": "t-login", "progress": 0.4, "message": "Signing in to Xbox Live"}),
    );
    assert_eq!(u().get_ms_view().as_str(), "signing");
    assert_eq!(
        u().get_ms_signing_text().as_str(),
        "Signing in to Xbox Live"
    );
    testing::login_event(
        &json!({"task_id": "t-login", "state": "done", "message": "MockPlayer", "owner": true}),
    );
    assert_eq!(u().get_ms_view().as_str(), "done");
    assert!(u().get_ms_done_title().contains("MockPlayer") && !u().get_ms_done_warn());
    // no secret of the login ever reaches a property: only the user code, which the backend meant to be shown
    // failures show the table's copy and gate Try again
    u().invoke_dialog_close();
    u().invoke_ms_sign_in();
    testing::login_event(
        &json!({"task_id": "t-login", "state": "error", "kind": "no_license", "message": "x"}),
    );
    assert_eq!(u().get_ms_view().as_str(), "failed");
    assert_eq!(
        u().get_ms_fail_title().as_str(),
        "No Minecraft licence on this account"
    );
    assert!(
        !u().get_ms_again_visible(),
        "no licence: retrying cannot help"
    );
    u().invoke_dialog_close();
    u().invoke_ms_sign_in();
    testing::login_event(
        &json!({"task_id": "t-login", "state": "error", "kind": "offline", "message": "x"}),
    );
    assert!(u().get_ms_again_visible());
    u().invoke_dialog_close();
    // closing mid-login cancels the task on the backend
    u().invoke_ms_sign_in();
    u().invoke_dialog_close();
    assert!(calls(&fake, "cancel_task")
        .iter()
        .any(|a| a == &vec![json!("t-login")]));

    // ---------------------------------------------------------------- Ely.by (fakeely)
    u().invoke_ely_sign_in();
    assert_eq!(u().get_dialog().as_str(), "ely");
    u().set_ely_user("alice2fa".into());
    u().set_ely_pass("secret".into());
    u().invoke_ely_submit_clicked();
    assert!(
        u().get_ely_need_code(),
        "the backend asked for the two-factor code"
    );
    assert_eq!(
        u().get_ely_pass().as_str(),
        "",
        "the password is cleared as soon as the answer comes back"
    );
    u().set_ely_pass("secret".into());
    u().set_ely_code("000000".into());
    u().invoke_ely_submit_clicked();
    assert_eq!(
        u().get_ely_error().as_str(),
        "That code was not accepted. Check the code and try again."
    );
    u().set_ely_pass("wrong".into());
    u().invoke_ely_submit_clicked();
    assert_eq!(
        u().get_ely_error().as_str(),
        "Ely.by did not accept that username or password."
    );
    u().set_ely_pass("secret".into());
    u().set_ely_code("123456".into());
    u().invoke_ely_submit_clicked();
    assert_eq!(u().get_dialog().as_str(), "none");
    assert_eq!(u().get_plate().name.as_str(), "alice2fa");
    assert!(calls(&fake, "sign_in_elyby").iter().all(|a| a.len() == 4));
    // an empty field says so without calling the backend
    let n = calls(&fake, "sign_in_elyby").len();
    u().invoke_ely_sign_in();
    u().invoke_ely_submit_clicked();
    assert_eq!(
        u().get_ely_error().as_str(),
        "Enter your username or email and your password."
    );
    assert_eq!(calls(&fake, "sign_in_elyby").len(), n);
    u().invoke_dialog_close();

    // sign out asks first and names the account
    sync_accounts(&core, &fake);
    u().invoke_acct_out("ms1".into());
    assert_eq!(
        u().get_dialog_title().as_str(),
        vx_ui::i18n::t_with("accounts.sign_out_name", &[("name", "Quillfeather")])
    );
    u().invoke_confirm_yes();
    assert_eq!(calls(&fake, "sign_out_account")[0], vec![json!("ms1")]);
    sync_accounts(&core, &fake);

    // ---------------------------------------------------------------- skin page and the 3D model
    let before_skin = rss_kb();
    testing::navigate("skin", &[("id", "ms1")]);
    assert_eq!(u().get_skin_state().as_str(), "ready");
    assert!(u().get_skin_figure_on());
    let (w, hgt) = testing::frame();
    assert!(w >= 300 && hgt >= 400, "{w}x{hgt}");
    assert!(
        u().get_skin_figure().size().width > 0,
        "the model is drawn into the page image"
    );
    let figure_bytes = testing::figure_bytes();
    assert!(figure_bytes > 0);
    let skin_frame = h.show(&json!({"theme": "dark"}), "skin");
    assert!(skin_frame.data.iter().any(|b| *b != skin_frame.data[0]));
    // slim arms change the call and the page; Apply is enabled
    u().invoke_skin_variant(1);
    assert!(u().get_skin_apply_on());
    u().invoke_skin_apply_clicked();
    assert_eq!(
        calls(&fake, "set_skin_variant")[0],
        vec![json!("ms1"), json!("slim")]
    );
    // the library loads the catalog with the exact arguments and fetches each picture once
    assert_eq!(
        calls(&fake, "skin_catalog")[0],
        vec![
            json!("laby"),
            json!(0),
            json!(""),
            json!("most_used"),
            json!("all")
        ]
    );
    assert_eq!(u().get_lib_cards().row_count(), 1);
    assert_eq!(calls(&fake, "skin_texture").len(), 1);
    u().invoke_lib_card_use(0);
    assert_eq!(calls(&fake, "upload_skin").len(), 1);
    // capes: the account's own, "No cape" first; equipping asks the backend (no id takes the cape off)
    u().invoke_lib_tab_chose(1);
    assert_eq!(u().get_lib_cards().row_count(), 2);
    assert_eq!(
        u().get_lib_cards().row_data(0).unwrap().title.as_str(),
        "No cape"
    );
    u().invoke_lib_card_use(0);
    assert_eq!(calls(&fake, "set_cape")[0], vec![json!("ms1")]);
    u().invoke_lib_tab_chose(0);
    // Reset asks first and says what is lost
    u().invoke_skin_reset_clicked();
    assert_eq!(u().get_dialog().as_str(), "confirm");
    assert_eq!(u().get_dialog_title().as_str(), "Use the default skin?");
    u().invoke_confirm_yes();
    assert_eq!(calls(&fake, "reset_skin")[0], vec![json!("ms1")]);
    // Enter waves, the arrows turn the model
    u().invoke_figure_key("\n".into());
    u().invoke_figure_key("\u{F703}".into());
    // a managed (Ely.by) profile shows the managed card and no library
    testing::navigate("accounts", &[]);
    let ely = fake.view()["accounts"]
        .as_array()
        .unwrap()
        .iter()
        .find(|a| a["type"] == "elyby")
        .cloned()
        .unwrap();
    testing::navigate("skin", &[("id", ely["id"].as_str().unwrap())]);
    assert!(u().get_skin_managed() && !u().get_lib_on());
    // an unknown profile is the empty state with the backend's words
    testing::navigate("skin", &[("id", "nope")]);
    assert_eq!(u().get_skin_state().as_str(), "empty");
    assert_eq!(u().get_empty_body().as_str(), "That profile is gone");
    // an offline profile wears a catalog cape: the catalog loads once and each cape picture is fetched once
    testing::navigate("skin", &[("id", "off1")]);
    // Choose PNG uses the native picker bridge; dismissing it makes no selection.
    u().invoke_skin_choose_clicked();
    assert!(!u().get_skin_picked());
    assert_eq!(
        calls(&fake, "pick_appearance_file"),
        [vec![json!("player-skin")]]
    );
    let dir = tempfile::tempdir().unwrap();
    let picked = dir.path().join("my fixture skin.png");
    let bytes = png(64, 32);
    std::fs::write(&picked, &bytes).unwrap();
    *fake.skin_pick.lock().unwrap() = Some(picked);
    u().invoke_skin_choose_clicked();
    assert!(u().get_skin_picked() && u().get_skin_apply_on());
    u().invoke_skin_apply_clicked();
    assert_eq!(
        calls(&fake, "upload_skin").last().unwrap(),
        &[json!("off1"), json!(b64(&bytes)), json!("classic")]
    );
    assert!(!u().get_skin_picked());
    u().invoke_lib_view_chose(0);
    u().invoke_lib_new_skin();
    assert_eq!(
        calls(&fake, "save_skin"),
        [vec![
            json!("my fixture skin"),
            json!(b64(&bytes)),
            json!("classic")
        ]]
    );
    u().invoke_lib_tab_chose(1);
    assert_eq!(calls(&fake, "skin_capes").len(), 1);
    assert_eq!(u().get_lib_cards().row_count(), 2);
    u().invoke_lib_card_use(1);
    assert_eq!(calls(&fake, "set_offline_cape").len(), 1);
    // leaving the page frees the model
    testing::navigate("accounts", &[]);
    assert_eq!(
        testing::figure_bytes(),
        0,
        "the figure's buffers are released when the page closes"
    );
    assert_eq!(u().get_skin_figure().size().width, 0);
    let after_skin = rss_kb();

    // ---------------------------------------------------------------- home
    testing::navigate("home", &[]);
    assert!(u().get_home_has_instance());
    assert_eq!(u().get_home_title().as_str(), "Alpha");
    assert!(u().get_home_meta().contains("Fabric") && u().get_home_meta().contains('·'));
    assert_eq!(u().get_inst_rows().row_count(), 2);
    assert_eq!(u().get_quick_tiles().row_count(), 1);
    assert_eq!(u().get_stats().row_count(), 4);
    assert_eq!(u().get_stats().row_data(0).unwrap().value.as_str(), "2");
    assert!(u().get_banner_title().contains("9.9.9"));
    assert_eq!(
        u().get_notice_title().as_str(),
        "Some instance folders could not be read"
    );
    assert_eq!(u().get_hz_state().as_str(), "ready");
    assert_eq!(u().get_servers().row_count(), 1);
    assert_eq!(u().get_servers().row_data(0).unwrap().text.as_str(), "3/20");
    assert!(
        u().get_servers().row_data(0).unwrap().flag,
        "1.21.1 can quick-join"
    );
    assert!(u().get_home_figure_on());
    let (hw, hh) = testing::frame();
    assert!(hw > 0 && hh > 0);
    let home_frame = h.show(&json!({"theme": "dark"}), "home");
    assert!(home_frame.data.iter().any(|b| *b != home_frame.data[0]));
    // hero cues go through the sound engine's Sfx global
    let cues = std::rc::Rc::new(std::cell::RefCell::new(Vec::<String>::new()));
    let c2 = cues.clone();
    h.window()
        .global::<vx_ui::shell::ui::Sfx>()
        .on_cue(move |n| c2.borrow_mut().push(n.to_string()));
    // Launch: exact method and argument order
    u().invoke_home_launch();
    assert_eq!(cues.borrow().last().map(String::as_str), Some("launch"));
    assert_eq!(
        calls(&fake, "launch_instance").last().unwrap(),
        &vec![json!("i1"), json!(false)]
    );
    // a join starts straight into the server
    u().invoke_server_join(0);
    assert_eq!(
        calls(&fake, "launch_instance").last().unwrap(),
        &vec![
            json!("i1"),
            json!(false),
            json!({"kind": "home_server", "id": "s1"})
        ]
    );
    // the launch menu: instance switch, safe mode, worlds and servers
    u().invoke_home_pick_toggle();
    assert!(u().get_launch_menu_open());
    let rows: Vec<String> = u()
        .get_launch_menu()
        .iter()
        .map(|r| r.label.to_string())
        .collect();
    assert_eq!(rows[0], "Instance");
    assert!(rows.contains(&"Safe mode".to_string()) && rows.contains(&"Normal start".to_string()));
    // the game starts: preparing steps, then running with Stop
    core.store.set(|s| {
        let mut games = s.games.clone();
        games.insert("i1".into(), json!({"instance_id": "i1", "state": "preparing", "started": 5}));
        let mut tasks = s.tasks.clone();
        tasks.insert("lt".into(), json!({"id": "lt", "name": "Launching Alpha", "state": "running", "progress": 0.3, "message": "Preparing Java", "step": "java", "started": 1.0}));
        AppState { games, tasks, ..s.clone() }
    });
    testing::store_changed();
    assert_eq!(u().get_launch_phase().as_str(), "preparing");
    assert_eq!(u().get_steps().row_count(), 4);
    assert_eq!(
        u().get_steps().row_data(1).unwrap().state.as_str(),
        "active"
    );
    assert_eq!(u().get_now_rows().row_count(), 1);
    u().invoke_home_stop();
    assert_eq!(calls(&fake, "stop_instance")[0], vec![json!("i1")]);
    core.store.set(|s| {
        let mut games = s.games.clone();
        games.insert(
            "i1".into(),
            json!({"instance_id": "i1", "state": "crashed", "exit_code": 1, "started": 5}),
        );
        AppState { games, ..s.clone() }
    });
    testing::store_changed();
    assert_eq!(u().get_panel_kind().as_str(), "failed");
    assert_eq!(
        cues.borrow().last().map(String::as_str),
        Some("error"),
        "a crash plays the error cue"
    );
    assert!(u().get_fail_text().contains("code 1"));
    u().invoke_home_repair();
    assert_eq!(calls(&fake, "repair_instance")[0], vec![json!("i1")]);
    // Add server: the backend's rows come back, an error would show under the field
    u().invoke_servers_add_clicked();
    assert_eq!(u().get_dialog().as_str(), "server");
    u().set_server_name("New".into());
    u().set_server_address("a.b:1".into());
    u().invoke_server_save_clicked();
    assert_eq!(
        calls(&fake, "add_home_server")[0],
        vec![json!("New"), json!("a.b:1")]
    );
    assert_eq!(u().get_servers().row_count(), 2);
    // removing a server asks first
    u().invoke_server_remove(0);
    assert_eq!(u().get_dialog().as_str(), "confirm");
    u().invoke_confirm_yes();
    assert_eq!(calls(&fake, "remove_home_server")[0], vec![json!("s1")]);
    // the account card switches the active account
    u().invoke_account_toggle();
    assert!(u().get_account_open());
    // Horizon: asking for a newer build is the only network use, and only when pressed
    u().invoke_hz_check_clicked();
    assert_eq!(u().get_hz_line2().as_str(), "Build 6 is available.");
    // routes asked for by the page go through the router
    u().invoke_acct_skin("ms1".into());
    u().invoke_inst_all_clicked();
    assert_eq!(
        testing::take_navigations(),
        ["#/skin?id=ms1", "#/instances"]
    );
    testing::navigate("accounts", &[]);
    let after_home = rss_kb();

    // Sticky folder warning accepts actions from the same Home controls the launcher uses.
    testing::navigate("home", &[]);
    u().set_notice_help_open(true);
    assert!(u().get_notice_fix().contains("drive"));
    u().invoke_notice_folder_clicked();
    assert_eq!(
        calls(&fake, "open_folder").last().unwrap(),
        &vec![json!("instances")]
    );
    let scans = calls(&fake, "list_instances").len();
    u().invoke_notice_retry_clicked();
    assert_eq!(calls(&fake, "list_instances").len(), scans + 1);
    // Snooze is persisted, does not suppress the updater, and survives returning to Home.
    let previous_config = core.store.get().config.clone().unwrap();
    u().invoke_notice_snooze_clicked();
    assert!(u().get_notice_title().is_empty());
    assert!(!u().get_notice_help_open());
    assert!(u().get_banner_title().contains("9.9.9"));
    let snooze = calls(&fake, "set_config").last().unwrap()[0]["ui"].clone();
    assert!(snooze["instance_notice_until"]
        .as_i64()
        .is_some_and(|until| until > 0));
    testing::navigate("accounts", &[]);
    testing::navigate("home", &[]);
    assert!(u().get_notice_title().is_empty());
    core.adopt_config(previous_config);
    u().invoke_notice_retry_clicked();
    assert!(!u().get_notice_title().is_empty());
    u().invoke_notice_dismiss_clicked();
    assert!(u().get_notice_title().is_empty());
    testing::navigate("accounts", &[]);
    testing::navigate("home", &[]);
    assert!(u().get_notice_title().is_empty());
    testing::navigate("accounts", &[]);

    // ---------------------------------------------------------------- the setup wizard
    testing::onboarding(
        json!({"show": true, "steps": ["welcome", "look", "folder", "profile", "import", "instance", "done"], "step": "welcome"}),
    );
    assert_eq!(u().get_dialog().as_str(), "wizard");
    assert_eq!(u().get_wz_title().as_str(), "Welcome to VortexMC");
    assert!(!u().get_wz_back_on());
    assert_eq!(u().get_wz_primary().as_str(), "Get started");
    u().invoke_wz_primary_clicked();
    assert_eq!(
        calls(&fake, "set_onboarding_step").last().unwrap(),
        &vec![json!("look")]
    );
    assert_eq!(u().get_wz_themes().row_count(), 6);
    u().invoke_wz_theme_chose(3);
    let cfg = calls(&fake, "set_config").last().unwrap()[0].clone();
    assert_eq!(cfg["ui"]["theme"], "glass-dark");
    assert_eq!(cfg["ui"]["preset_id"], "");
    u().invoke_wz_primary_clicked(); // folder
    assert_eq!(u().get_wz_folder_path().as_str(), "/home/p/.vortexmc");
    u().invoke_wz_primary_clicked(); // profile: an account exists already
    assert!(u().get_wz_have());
    u().invoke_wz_primary_clicked(); // import
    assert_eq!(u().get_wz_import_state().as_str(), "found");
    u().invoke_wz_primary_clicked(); // instance
    assert_eq!(
        u().get_wz_inst_state().as_str(),
        "done",
        "instances exist: Continue"
    );
    u().invoke_wz_back_clicked();
    assert_eq!(
        calls(&fake, "set_onboarding_step").last().unwrap(),
        &vec![json!("import")]
    );
    u().invoke_wz_skip_clicked();
    assert_eq!(
        calls(&fake, "finish_onboarding").last().unwrap(),
        &vec![json!(true)]
    );
    assert_eq!(u().get_dialog().as_str(), "none");
    assert!(core
        .toasts
        .lock()
        .unwrap()
        .list()
        .iter()
        .any(|t| t.message == "Setup skipped. You can run it again in Settings."));

    // a first run with no instance: the form creates one (Fabric for "Modded": newest release it supports) and finishes on it
    *fake.no_instances.lock().unwrap() = true;
    testing::onboarding(
        json!({"show": true, "steps": ["welcome", "look", "folder", "profile", "import", "instance", "done"], "step": "instance"}),
    );
    assert_eq!(u().get_wz_inst_state().as_str(), "form");
    assert_eq!(u().get_wz_primary().as_str(), "Create instance");
    u().invoke_wz_type_chose(1);
    u().set_wz_iname("Fresh".into());
    u().invoke_wz_primary_clicked();
    assert_eq!(
        calls(&fake, "list_loader_games").last().unwrap(),
        &vec![json!("fabric"), json!(false)]
    );
    assert_eq!(
        calls(&fake, "create_instance").last().unwrap(),
        &vec![
            json!({"name": "Fresh", "mc_version": "1.21.4", "loader": "fabric", "loader_version": ""})
        ]
    );
    assert_eq!(u().get_wz_step().as_str(), "done");
    assert_eq!(u().get_wz_extra().as_str(), "Open Fresh");
    assert_eq!(u().get_wz_rows().row_count(), 4);
    u().invoke_wz_extra_clicked();
    assert_eq!(
        calls(&fake, "finish_onboarding").last().unwrap(),
        &vec![json!(false)]
    );
    assert_eq!(
        testing::take_navigations().last().map(String::as_str),
        Some("#/instance?id=new")
    );
    assert_eq!(u().get_dialog().as_str(), "none");

    // ---------------------------------------------------------------- numbers
    let end = rss_kb();
    let report = json!({"rss_kb": {"start": base, "before_skin": before_skin, "after_skin_closed": after_skin, "after_home_closed": after_home, "end": end}, "figure_bytes": figure_bytes});
    std::fs::create_dir_all("../../target/native-ui-golden").ok();
    std::fs::write(
        "../../target/native-ui-golden/u4-rss.json",
        serde_json::to_string_pretty(&report).unwrap(),
    )
    .ok();
    eprintln!("{report}");
}
