//! tests/test_microsoft.py::test_gate_blocks_without_an_owner, through the Horizon bridge: with Microsoft sign-in and the
//! owner gate on and no owner signed in, Horizon cannot be installed, prepared or launched. Its own test binary, because
//! it switches process-wide settings (VORTEX_MS_LOGIN, VORTEX_OWNER_GATE).

use serde_json::json;

fn call(app: &vx_shell::app::App, m: &str, args: serde_json::Value) -> serde_json::Value {
    vx_shell::dispatch::dispatch(&app.registry, m, args.as_array().unwrap().clone())
}

#[test]
fn gate_blocks_without_an_owner() {
    std::env::set_var("VORTEX_MS_LOGIN", "1");
    std::env::set_var("VORTEX_OWNER_GATE", "1");
    std::env::set_var("VORTEX_MS_CLIENT_ID", "client");
    std::env::set_var("VORTEXMC_TOKEN_STORE", "memory");
    let d = tempfile::tempdir().unwrap();
    let app = vx_shell::app::App::build(
        vx_core::context::AppContext::create(Some(d.path().join("home"))).unwrap(),
    );
    app.accounts.accounts.add_offline("Steve").unwrap();
    for m in ["horizon_install", "horizon_prepare"] {
        assert_eq!(
            call(&app, m, json!([]))["error"]["code"],
            "owner_required",
            "{m}"
        );
    }
    assert_eq!(
        call(&app, "horizon_status", json!([]))["data"]["owner"],
        false
    );
    let made = call(&app, "create_instance", json!([{"type": "horizon"}]))["data"].clone();
    assert_eq!(
        call(&app, "launch_instance", json!([made["id"]]))["error"]["code"],
        "owner_required"
    );
}
