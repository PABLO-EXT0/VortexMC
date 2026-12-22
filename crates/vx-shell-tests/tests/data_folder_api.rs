//! test_data_folder.py::test_the_bridge_reports_and_refuses, plus the folder dialog slot. Its own binary: it sets
//! VORTEXMC_HOME for the whole process.

use serde_json::json;

#[test]
fn the_bridge_reports_and_refuses() {
    std::env::set_var("VORTEX_MS_LOGIN", "0");
    std::env::set_var("VORTEXMC_TOKEN_STORE", "memory");
    let d = tempfile::tempdir().unwrap();
    // the pointer file lives in the per-OS default folder: keep it inside the test's temp folder
    std::env::set_var("XDG_DATA_HOME", d.path().join("xdg"));
    let ctx = vx_core::context::AppContext::create(Some(d.path().join("home"))).unwrap();
    let app = vx_shell::app::App::build(ctx);
    let call = |m: &str| vx_shell::dispatch::dispatch(&app.registry, m, vec![]);

    // no dialog wired (a headless run): choosing is refused with the Python message
    std::env::remove_var("VORTEXMC_HOME");
    assert_eq!(
        call("choose_data_folder")["error"]["message"],
        "Choosing a folder is not available here."
    );

    // a dialog that is cancelled answers null; one that picks a folder sets it pending
    let picked = d.path().join("games");
    let p = picked.clone();
    *app.home.pick_folder.lock().unwrap() = Some(std::sync::Arc::new(move || Ok(Some(p.clone()))));
    let r = call("choose_data_folder");
    // the move runs in a task; the pointer switches when it is done
    let task = r["data"]["task"]["id"].as_str().unwrap().to_owned();
    let t = app.ctx.tasks.get(&task).unwrap();
    for _ in 0..1200 {
        if t.finished() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(25));
    }
    assert_eq!(t.state(), "done", "{r}");
    let view = call("get_data_folder");
    assert_eq!(
        view["data"]["pending"],
        vx_core::security::resolve(&picked)
            .to_string_lossy()
            .to_string(),
        "{view}"
    );
    *app.home.pick_folder.lock().unwrap() = Some(std::sync::Arc::new(|| Ok(None)));
    assert_eq!(
        call("choose_data_folder"),
        json!({"ok": true, "data": null})
    );

    // --home / VORTEXMC_HOME decides the folder: reported as locked, and nothing can change it
    std::env::set_var("VORTEXMC_HOME", d.path().join("home"));
    assert_eq!(call("get_data_folder")["data"]["locked"], true);
    assert_eq!(call("reset_data_folder")["ok"], false);
    std::env::remove_var("VORTEXMC_HOME");
}
