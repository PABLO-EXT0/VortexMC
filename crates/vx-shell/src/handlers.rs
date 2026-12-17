//! The bridge methods of api.py and the window ones of api_app.py / api_home.py (restart_app).

use crate::app::App;
use serde_json::{json, Value};
use std::time::Duration;
use vx_core::bridge::Registry;
use vx_core::config::{microsoft_login_enabled, owner_gate_enabled};
use vx_core::release_info::{APP_NAME, VERSION};
use vx_core::VxError;

pub const RESTART_DELAY: Duration = Duration::from_millis(600);

/// Methods this module registers (kept in step with `register` by a test).
pub const METHODS: &[&str] = &[
    "app_info",
    "get_config",
    "set_config",
    "get_paths",
    "open_folder",
    "get_log_tail",
    "list_tasks",
    "start_demo_task",
    "cancel_task",
    "report_ui_error",
    "window_action",
    "window_resize",
    "quit_app",
    "restart_app",
];

/// `sys.platform`
pub fn platform() -> &'static str {
    if cfg!(windows) {
        "win32"
    } else if cfg!(target_os = "macos") {
        "darwin"
    } else {
        "linux"
    }
}

pub fn register(reg: &mut Registry, app: &App) {
    let ctx = app.ctx.clone();
    reg.add("app_info", move |_| {
        let ms = microsoft_login_enabled();
        Ok(json!({
            "name": APP_NAME, "version": VERSION, "platform": platform(),
            // the About page labels this "Python"; the Rust build reports its compiler (parity note in the ledger)
            "python": format!("Rust {}", crate::dispatch::RUSTC_VERSION),
            "data_dir": ctx.paths.root.to_string_lossy(),
            "configured": ctx.secrets.status(), "microsoft_problem": ctx.secrets.microsoft_problem(),
            "features": {"microsoft_login": ms, "owner_gate": ms && owner_gate_enabled()},
            "warnings": ctx.config.warnings(),
        }))
    });
    let ctx = app.ctx.clone();
    reg.add("get_config", move |_| Ok(ctx.config.get()));
    let (hooks, appearance) = (app.config_hooks.clone(), app.home.appearance.clone());
    reg.add("set_config", move |a| {
        let patch = Value::Object(a.dict(0, "patch")?);
        let out = appearance.apply_config_patch(patch)?;
        for h in hooks.lock().unwrap().iter() {
            h(); // tray and Discord presence follow their settings at once
        }
        Ok(out)
    });
    let ctx = app.ctx.clone();
    reg.add("get_paths", move |_| Ok(ctx.paths.as_dict()));
    let ctx = app.ctx.clone();
    reg.add("open_folder", move |a| {
        let key = a.str_max(0, "which", 32)?;
        let path = ctx
            .paths
            .folder(&key)
            .ok_or_else(|| VxError::validation(format!("Unknown folder: {key}")))?;
        std::fs::create_dir_all(&path)
            .map_err(|e| VxError::fs(vx_core::fsutil::os_error(&e, &path)))?;
        vx_core::osutil::open_path(&path)?;
        Ok(json!(path.to_string_lossy()))
    });
    let ctx = app.ctx.clone();
    reg.add("get_log_tail", move |a| {
        Ok(json!(ctx.logs.tail(a.int(0, "limit", 1, 1000)? as usize)))
    });
    let ctx = app.ctx.clone();
    reg.add("list_tasks", move |_| Ok(json!(ctx.tasks.list())));
    let ctx = app.ctx.clone();
    reg.add("start_demo_task", move |a| {
        let n = a.int(0, "seconds", 1, 60)?;
        let task = ctx
            .tasks
            .start(&format!("Demo task ({n}s)"), true, move |t| {
                let steps = (n * 10).max(1);
                for i in 0..steps {
                    t.check_cancelled()?;
                    std::thread::sleep(Duration::from_millis(100));
                    t.update(
                        Some((i + 1) as f64 / steps as f64),
                        Some(&format!("Step {} of {steps}", i + 1)),
                        None,
                    );
                }
                Ok(Value::Null)
            });
        Ok(task.to_value())
    });
    let ctx = app.ctx.clone();
    reg.add("cancel_task", move |a| {
        Ok(json!(ctx
            .tasks
            .cancel(&a.str_max(0, "task_id", 64)?, "")?))
    });
    reg.add("report_ui_error", move |a| {
        let message = a.str_max(0, "message", 2000)?;
        let stack: String = a
            .get(1)
            .as_str()
            .map(|s| s.chars().take(8000).collect())
            .unwrap_or_default();
        tracing::error!(target: "vortexmc.ui", "UI error: {message}\n{stack}");
        Ok(json!(true))
    });
    let w = app.window.clone();
    reg.add("window_action", move |a| {
        w.frame_action(a.get(0).as_str().unwrap_or("\u{0}"))
    });
    let w = app.window.clone();
    reg.add("window_resize", move |a| {
        let (width, height) = (
            a.int(0, "width", 900, 10000)?,
            a.int(1, "height", 600, 10000)?,
        );
        Ok(json!(w.frame_resize(width, height)))
    });
    let w = app.window.clone();
    reg.add("quit_app", move |_| {
        w.quit();
        Ok(json!(true))
    });
    let w = app.window.clone();
    reg.add("restart_app", move |_| {
        restart(&w, vx_core::proc::start_new_copy, RESTART_DELAY)
    });
}

/// `restart_app`: a new copy first (its failure is the reply), then the window closes after `delay` so the reply
/// reaches the page. The spawn is a parameter so a test never starts a launcher.
pub fn restart(
    w: &std::sync::Arc<crate::window_ctl::WindowController>,
    spawn: impl FnOnce() -> vx_core::VxResult<()>,
    delay: Duration,
) -> vx_core::VxResult<Value> {
    spawn()?;
    let w = w.clone();
    std::thread::spawn(move || {
        std::thread::sleep(delay);
        w.quit();
    });
    Ok(json!(true))
}
