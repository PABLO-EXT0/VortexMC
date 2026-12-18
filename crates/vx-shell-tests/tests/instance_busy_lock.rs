//! The per-instance busy lock, through the real bridge: an instance operation is refused while another task holds the
//! instance, and runs again once that task has finished.
use serde_json::{json, Value};
use std::sync::mpsc;
use std::time::{Duration, Instant};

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

fn instance_id(app: &vx_shell::app::App) -> String {
    app.launch
        .instances
        .create(vx_game::instances::CreateSpec {
            name: &json!("Bridge test"),
            mc_version: "1.21.4",
            memory_mb: &json!(4096),
            kind: "vanilla",
            loader: "",
            loader_version: "",
            channel: "nightly",
            fast: false,
        })
        .unwrap()["id"]
        .as_str()
        .unwrap()
        .to_string()
}

/// A task that holds the instance until the returned sender is used.
fn hold(
    app: &vx_shell::app::App,
    iid: &str,
) -> (std::sync::Arc<vx_core::tasks::Task>, mpsc::Sender<()>) {
    let (tx, rx) = mpsc::channel::<()>();
    let task = app
        .ctx
        .tasks
        .try_start_instance(
            iid.to_string(),
            "Bridge test",
            "Installing mods in Bridge test",
            true,
            None,
            move |_| {
                let _ = rx.recv();
                Ok(Value::Null)
            },
        )
        .unwrap();
    (task, tx)
}

fn assert_refused_while_busy(v: &Value) {
    assert_eq!(v["ok"], false, "{v}");
    assert_eq!(v["error"]["code"], "instance_busy", "{v}");
    assert_eq!(
        v["error"]["message"],
        "Bridge test is already running for this instance: Installing mods in Bridge test. Wait for it to finish.",
        "{v}"
    );
}

#[test]
fn instance_operations_are_refused_while_a_task_holds_the_instance() {
    let (_d, app) = app();
    let iid = instance_id(&app);
    let (task, go) = hold(&app, &iid);
    // content (mods), backups, health repair, rename and delete, Horizon convert: all share the one busy lock
    assert_refused_while_busy(&call(&app, "remove_mod", json!([iid, "missing.jar"])));
    assert_refused_while_busy(&call(&app, "backup_instance", json!([iid])));
    assert_refused_while_busy(&call(&app, "repair_instance", json!([iid])));
    assert_refused_while_busy(&call(
        &app,
        "update_instance",
        json!([iid, {"name": "Renamed"}]),
    ));
    assert_refused_while_busy(&call(&app, "delete_instance", json!([iid, "trash"])));
    assert_refused_while_busy(&call(&app, "horizon_convert_instance", json!([iid, true])));
    // the busy instance is shown as busy, with the task that holds it
    let view = call(&app, "list_instances", json!([]));
    let shown = view["data"]["instances"]
        .as_array()
        .unwrap()
        .iter()
        .find(|i| i["id"] == iid.as_str())
        .unwrap()
        .clone();
    assert_eq!(shown["downloading"], true);
    assert_eq!(shown["busy_task"], "Installing mods in Bridge test");

    go.send(()).unwrap();
    let until = Instant::now() + Duration::from_secs(2);
    while !task.finished() && Instant::now() < until {
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(task.finished());
    // once that task has finished, the same rename goes through
    let renamed = call(&app, "update_instance", json!([iid, {"name": "Renamed"}]));
    assert_eq!(renamed["ok"], true, "{renamed}");
    assert_eq!(renamed["data"]["name"], "Renamed");
}
