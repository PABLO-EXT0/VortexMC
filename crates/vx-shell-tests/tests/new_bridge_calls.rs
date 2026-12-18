//! Integration coverage for bridge arguments added for the new UI.
use serde_json::{json, Value};

fn app() -> (tempfile::TempDir, vx_shell::app::App) {
    std::env::set_var("VORTEX_MS_LOGIN", "0");
    std::env::set_var("VORTEXMC_TOKEN_STORE", "memory");
    let d = tempfile::tempdir().unwrap();
    let ctx = vx_core::context::AppContext::create(Some(d.path().join("home"))).unwrap();
    (d, vx_shell::app::App::build(ctx))
}

fn call(app: &vx_shell::app::App, method: &str, args: Value) -> Value {
    vx_shell::dispatch::dispatch(&app.registry, method, args.as_array().unwrap().clone())
}

fn instance(app: &vx_shell::app::App, kind: &str) -> Value {
    app.launch
        .instances
        .create(vx_game::instances::CreateSpec {
            name: &json!("Bridge test"),
            mc_version: "1.21.4",
            memory_mb: &json!(4096),
            kind,
            loader: "",
            loader_version: "",
            channel: "nightly",
            fast: false,
        })
        .unwrap()
}

#[test]
fn live_downloads_and_pause_resume_all_filter_download_tasks() {
    use std::sync::mpsc;
    use std::time::{Duration, Instant};
    let (_d, app) = app();
    let (ready_tx, ready_rx) = mpsc::channel();
    let download = app.ctx.tasks.start("fake download", true, move |task| {
        task.set_public(json!({"download":true,"icon":"package","percent":0.25,"bytes_done":25,"bytes_total":100}));
        ready_tx.send(()).unwrap();
        loop {
            task.check_cancelled()?;
            std::thread::sleep(Duration::from_millis(5));
        }
    });
    ready_rx.recv_timeout(Duration::from_secs(2)).unwrap();
    let live = call(&app, "list_live_downloads", json!([]));
    assert_eq!(live["data"].as_array().unwrap().len(), 1, "{live}");
    assert_eq!(live["data"][0]["id"], download.id);
    assert_eq!(live["data"][0]["bytes_done"], 25);
    let paused = call(&app, "pause_all_downloads", json!([]));
    assert_eq!(paused["data"]["paused"], 1, "{paused}");
    let until = Instant::now() + Duration::from_secs(2);
    while !download.finished() && Instant::now() < until {
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(download.finished());
    assert_eq!(download.cancel_mode(), "pause");
    assert_eq!(
        call(&app, "resume_all_downloads", json!([]))["data"],
        Value::Null
    );
}

fn png64() -> Vec<u8> {
    fn crc(data: &[u8]) -> u32 {
        let mut c = 0xffff_ffffu32;
        for b in data {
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
    fn chunk(kind: &[u8], data: &[u8]) -> Vec<u8> {
        let mut body = kind.to_vec();
        body.extend_from_slice(data);
        let mut out = (data.len() as u32).to_be_bytes().to_vec();
        out.extend_from_slice(&body);
        out.extend_from_slice(&crc(&body).to_be_bytes());
        out
    }
    let mut ihdr = 64u32.to_be_bytes().to_vec();
    ihdr.extend_from_slice(&64u32.to_be_bytes());
    ihdr.extend_from_slice(&[8, 6, 0, 0, 0]);
    let mut raw = Vec::new();
    for _ in 0..64 {
        raw.push(0);
        raw.extend(std::iter::repeat_n(0u8, 256));
    }
    let mut z = vec![0x78, 0x01];
    let mut chunks = raw.chunks(65535).peekable();
    while let Some(c) = chunks.next() {
        z.push(if chunks.peek().is_none() { 1 } else { 0 });
        z.extend_from_slice(&(c.len() as u16).to_le_bytes());
        z.extend_from_slice(&(!(c.len() as u16)).to_le_bytes());
        z.extend_from_slice(c);
    }
    let (mut a, mut b) = (1u32, 0u32);
    for byte in &raw {
        a = (a + u32::from(*byte)) % 65521;
        b = (b + a) % 65521;
    }
    z.extend_from_slice(&((b << 16) | a).to_be_bytes());
    let mut out = b"\x89PNG\r\n\x1a\n".to_vec();
    out.extend(chunk(b"IHDR", &ihdr));
    out.extend(chunk(b"IDAT", &z));
    out.extend(chunk(b"IEND", &[]));
    out
}

#[test]
fn direct_server_address_is_a_quick_play_target_without_a_saved_server() {
    let (_d, app) = app();
    let made = instance(&app, "vanilla");
    let id = made["id"].clone();
    // A direct target must resolve without relying on servers.dat. With no account, launch then
    // stops at the expected account gate, after Quick Play has parsed and normalized the address.
    let r = call(
        &app,
        "launch_instance",
        json!([id, false, null, "play.example.org"]),
    );
    assert_eq!(r["error"]["code"], "no_account", "{r}");
    // The address argument selects server Quick Play even when the optional quick argument
    // describes an invalid saved world. A no-account error means resolution succeeded first.
    let override_target = call(
        &app,
        "launch_instance",
        json!([id, false, {"kind":"world","folder":"missing-world"}, "play.example.org"]),
    );
    assert_eq!(
        override_target["error"]["code"], "no_account",
        "{override_target}"
    );
    let bad = call(
        &app,
        "launch_instance",
        json!([id, false, null, "bad host"]),
    );
    assert_eq!(bad["error"]["code"], "validation", "{bad}");
}

#[test]
fn saved_skin_origin_id_round_trips_through_the_bridge() {
    use base64::Engine;
    let (_d, app) = app();
    let data = base64::engine::general_purpose::STANDARD.encode(png64());
    let saved = call(
        &app,
        "save_skin",
        json!(["From catalog", data, "classic", "catalog-skin-42"]),
    );
    assert_eq!(saved["ok"], true, "{saved}");
    assert_eq!(saved["data"]["origin_id"], "catalog-skin-42");
    let listed = call(&app, "list_saved_skins", json!([]));
    assert_eq!(listed["data"][0]["origin_id"], "catalog-skin-42");
    assert_eq!(
        call(&app, "save_skin", json!(["bad", "not-png", "classic", "x"]))["error"]["code"],
        "validation"
    );
}

#[test]
fn horizon_setup_status_points_to_first_incomplete_step() {
    let (_d, app) = app();
    let before = call(&app, "horizon_setup_status", json!([]));
    assert_eq!(before["data"]["next"], "player");
    call(&app, "add_offline_account", json!(["Setup_Player"]));
    let after_player = call(&app, "horizon_setup_status", json!([]));
    assert_eq!(after_player["data"]["player"], true);
    assert_eq!(after_player["data"]["next"], "tools");
    // the method takes no arguments: an extra one is refused, as Python's TypeError would
    assert_eq!(
        call(&app, "horizon_setup_status", json!(["ignored"]))["ok"],
        false
    );
}

#[test]
fn horizon_instance_build_rows_include_recursive_build_size() {
    let (_d, app) = app();
    let made = instance(&app, "horizon");
    let id = made["id"].as_str().unwrap();
    let build = app.horizon.horizon.build_dir("test-build").unwrap();
    std::fs::create_dir_all(build.join("nested")).unwrap();
    let record = json!({"id":"test-build","title":"Test build","horizon":"1.0","installed":1});
    let record_bytes = record.to_string();
    std::fs::write(build.join(vx_horizon::runtime::BUILD_FILE), &record_bytes).unwrap();
    std::fs::write(build.join("nested/payload.bin"), [7u8; 37]).unwrap();
    let result = call(&app, "horizon_instance_builds", json!([id]));
    assert_eq!(result["ok"], true, "{result}");
    assert_eq!(result["data"]["options"][0]["value"], "test-build");
    assert_eq!(
        result["data"]["options"][0]["size"],
        record_bytes.len() as u64 + 37
    );
    assert_eq!(
        call(&app, "horizon_instance_builds", json!(["missing"]))["error"]["code"],
        "not_found"
    );
}
