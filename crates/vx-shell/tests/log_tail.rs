//! test_api.py::test_log_tail_captures_ui_errors. Its own test binary: the log ring belongs to the first context a process
//! makes, so this must be the only one.

use serde_json::json;

#[test]
fn log_tail_captures_ui_errors() {
    std::env::set_var("VORTEX_MS_LOGIN", "0");
    std::env::set_var("VORTEXMC_TOKEN_STORE", "memory");
    let d = tempfile::tempdir().unwrap();
    let ctx = vx_core::context::AppContext::create(Some(d.path().join("home"))).unwrap();
    let app = vx_shell::app::App::build(ctx);
    let call = |m: &str, a| vx_shell::dispatch::dispatch(&app.registry, m, a);
    call(
        "report_ui_error",
        vec![json!("boom from js"), json!("stack")],
    );
    let lines = call("get_log_tail", vec![json!(50)])["data"].clone();
    assert!(
        lines
            .as_array()
            .unwrap()
            .iter()
            .any(|l| l.as_str().unwrap().contains("boom from js")),
        "{lines}"
    );
}
