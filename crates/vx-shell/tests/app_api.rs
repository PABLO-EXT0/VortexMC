//! Port of test_app_api.py: the launcher-level bridge (integrations view, settings validation, updater wiring) and the
//! window-side methods that need no window. No network: the update source is switched off before the app is built.

use serde_json::{json, Value};

fn app() -> (tempfile::TempDir, vx_shell::app::App) {
    std::env::set_var("VORTEX_MS_LOGIN", "0");
    std::env::set_var("VORTEXMC_TOKEN_STORE", "memory");
    // a development build honors these; "unconfigured" means the updater never touches the network
    std::env::set_var("VORTEX_UPDATE_REPO", "");
    std::env::set_var("VORTEX_UPDATE_KEY", "");
    std::env::set_var("VORTEX_DISCORD_CLIENT_ID", "123456789012345678");
    let d = tempfile::tempdir().unwrap();
    let ctx = vx_core::context::AppContext::create(Some(d.path().join("home"))).unwrap();
    (d, vx_shell::app::App::build(ctx))
}

fn call(app: &vx_shell::app::App, m: &str, a: Vec<Value>) -> Value {
    vx_shell::dispatch::dispatch(&app.registry, m, a)
}

#[test]
fn integrations_view_has_no_secrets_and_the_expected_shape() {
    let (_d, app) = app();
    let r = call(&app, "get_integrations", vec![]);
    let d = &r["data"];
    assert_eq!(
        d["discord"],
        json!({"configured": true, "enabled": false, "state": "off", "message": ""})
    );
    assert!(d["tray"]["active"] == false && d["tray"]["supported"].is_boolean());
    assert!(d["update"]["state"] == "unconfigured" && d["update"]["current"].is_string());
    assert!(!d.to_string().contains("123456789012345678"));
}

#[test]
fn launcher_settings_are_validated() {
    let (_d, app) = app();
    let ok = call(
        &app,
        "set_config",
        vec![
            json!({"launcher": {"discord_rpc": true, "discord_detail": "full", "tray": true, "close_to_tray": true}}),
        ],
    );
    assert!(ok["ok"] == true && ok["data"]["launcher"]["discord_detail"] == "full");
    for bad in [
        json!({"discord_detail": "everything"}),
        json!({"discord_rpc": "yes"}),
        json!({"tray": 1}),
        json!({"sneaky": true}),
    ] {
        assert_eq!(
            call(&app, "set_config", vec![json!({"launcher": bad})])["ok"],
            false
        );
    }
    assert_eq!(
        call(&app, "get_config", vec![])["data"]["launcher"]["discord_rpc"],
        true
    );
}

#[test]
fn discord_defaults_are_private() {
    let (_d, app) = app();
    let l = &call(&app, "get_config", vec![])["data"]["launcher"];
    assert!(l["discord_rpc"] == false && l["discord_detail"] == "minimal");
    assert!(l["tray"] == false && l["close_to_tray"] == false);
}

#[test]
fn update_check_without_a_release_is_a_state_not_an_error() {
    let (_d, app) = app();
    let r = call(&app, "check_for_updates", vec![]);
    assert!(r["ok"] == true && r["data"]["state"] == "unconfigured");
    assert_eq!(call(&app, "install_update", vec![])["ok"], true); // starts a task that fails with a readable message
    let mut last = Value::Null;
    for _ in 0..200 {
        let tasks = call(&app, "list_tasks", vec![])["data"].clone();
        last = tasks
            .as_array()
            .and_then(|t| t.last().cloned())
            .unwrap_or(Value::Null);
        if last["state"].is_string() && last["state"] != "running" {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    assert!(last["state"] == "error" && last["error"].as_str().is_some_and(|e| !e.is_empty()));
}

#[test]
fn release_notes_for_a_switched_off_or_unconfigured_copy_are_null() {
    let (_d, app) = app();
    assert_eq!(
        call(&app, "get_release_notes", vec![json!("1.0.8")]),
        json!({"ok": true, "data": null})
    );
    assert_eq!(
        call(&app, "get_release_notes", vec![json!("")])["ok"],
        false
    );
}

#[test]
fn startup_marks_are_kept_as_named_numbers_only_and_the_last_twenty() {
    let (d, app) = app();
    let r = call(
        &app,
        "report_startup",
        vec![
            json!({"first_paint": 123.456, "interactive": -1, "kind": "cold", "splash": true, "evil": "x", "boot_ms": true}),
        ],
    );
    assert_eq!(
        r["data"],
        json!({"first_paint": 123.5, "kind": "cold", "splash": true})
    );
    assert_eq!(
        call(&app, "report_startup", vec![json!({"nothing": 1})])["data"],
        json!({})
    );
    assert_eq!(call(&app, "report_startup", vec![json!("x")])["ok"], false);
    for i in 0..25 {
        call(&app, "report_startup", vec![json!({"first_paint": i})]);
    }
    let rows: Vec<Value> =
        serde_json::from_str(&std::fs::read_to_string(d.path().join("home/startup.json")).unwrap())
            .unwrap();
    assert!(rows.len() == 20 && rows[19]["first_paint"] == 24.0);
}

#[test]
fn housekeeping_runs_inside_the_runtime_without_panicking() {
    let (_d, app) = app();
    let rt = tokio::runtime::Runtime::new().unwrap();
    let _in_runtime = rt.enter(); // what both shells do before calling it
    let done = app.housekeeping().expect("thread spawned").join();
    assert!(done.is_ok(), "housekeeping thread panicked");
    app.stop();
}

/// test_accounts_instances.py::test_api_errors_are_envelopes
#[test]
fn bad_calls_come_back_as_error_envelopes() {
    let t = tempfile::tempdir().unwrap();
    std::env::set_var("VORTEX_MS_LOGIN", "0");
    std::env::set_var("VORTEXMC_TOKEN_STORE", "memory");
    let app = vx_shell::app::App::build(
        vx_core::context::AppContext::create(Some(t.path().join("home"))).unwrap(),
    );
    for (method, args, code) in [
        ("launch_instance", serde_json::json!(["nope"]), "not_found"),
        ("get_instance", serde_json::json!(["../x"]), "validation"),
        ("create_instance", serde_json::json!(["x"]), "validation"),
        (
            "add_offline_account",
            serde_json::json!(["a"]),
            "validation",
        ),
        ("remove_java", serde_json::json!(["../x"]), "validation"),
        ("export_console", serde_json::json!(["nope"]), "not_found"),
        ("install_java", serde_json::json!([7]), "validation"),
    ] {
        let r =
            vx_shell::dispatch::dispatch(&app.registry, method, args.as_array().unwrap().clone());
        assert_eq!(r["ok"], false, "{method}: {r}");
        assert_eq!(r["error"]["code"], code, "{method}: {r}");
    }
}

/// test_security_center.py, the confirmation gates through the real bridge.
#[cfg(target_os = "linux")]
#[test]
fn risky_settings_and_unknown_sites_ask_first_then_are_audited() {
    use serde_json::{json, Value};
    use std::os::unix::fs::PermissionsExt;
    let t = tempfile::tempdir().unwrap();
    std::env::set_var("VORTEX_MS_LOGIN", "0");
    std::env::set_var("VORTEXMC_TOKEN_STORE", "memory");
    // a fake opener: never a real browser
    let bin = t.path().join("bin");
    std::fs::create_dir(&bin).unwrap();
    let log = bin.join("opened.txt");
    let script = bin.join("xdg-open");
    std::fs::write(
        &script,
        format!("#!/bin/sh\nprintf '%s\\n' \"$1\" >> {}\n", log.display()),
    )
    .unwrap();
    std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
    let path = std::env::var("PATH").unwrap_or_default();
    std::env::set_var("PATH", format!("{}:{path}", bin.display()));
    let app = vx_shell::app::App::build(
        vx_core::context::AppContext::create(Some(t.path().join("home"))).unwrap(),
    );
    let call = |m: &str, a: Value| {
        vx_shell::dispatch::dispatch(&app.registry, m, a.as_array().unwrap().clone())
    };
    let made = call(
        "create_instance",
        json!([{"name": "R", "mc_version": "1.21.1"}]),
    );
    let id = made["data"]["id"].clone();
    let r = call(
        "update_instance",
        json!([id, {"jvm_args": "-javaagent:x.jar"}]),
    );
    assert_eq!(r["error"]["code"], "confirm_required", "{r}");
    assert_eq!(r["error"]["details"]["risks"][0]["level"], "red");
    let r = call(
        "update_instance",
        json!([id, {"java_path": "/opt/java/bin/java"}]),
    );
    assert_eq!(r["error"]["code"], "confirm_required", "{r}");
    let r = call(
        "update_instance",
        json!([id, {"jvm_args": "-javaagent:x.jar"}, true]),
    );
    assert_eq!(r["data"]["jvm_args"], "-javaagent:x.jar", "{r}");
    for patch in [json!({"jvm_args": ""}), json!({"memory_mb": 2048})] {
        assert_eq!(call("update_instance", json!([id, patch]))["ok"], true);
    }
    let opened = || std::fs::read_to_string(&log).unwrap_or_default();
    let r = call("open_content_page", json!(["https://example.com/page"]));
    assert_eq!(r["error"]["code"], "confirm_required", "{r}");
    assert_eq!(r["error"]["details"]["host"], "example.com");
    assert_eq!(opened(), "");
    assert_eq!(
        call("open_content_page", json!(["https://modrinth.com/mod/x"]))["ok"],
        true
    );
    assert_eq!(
        call(
            "open_content_page",
            json!(["https://example.com/page", true])
        )["ok"],
        true
    );
    assert_eq!(
        call(
            "open_content_page",
            json!(["http://example.com/page", true])
        )["ok"],
        false
    );
    for _ in 0..200 {
        if opened().lines().count() >= 2 {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    std::env::set_var("PATH", path);
    assert_eq!(
        opened().lines().collect::<Vec<_>>(),
        ["https://modrinth.com/mod/x", "https://example.com/page"]
    );
    let audit = call("list_audit_log", json!([]))["data"].to_string();
    assert!(
        audit.contains("jvm_args_change") && audit.contains("open_external_url"),
        "{audit}"
    );
}
