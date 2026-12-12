//! Shared by the Horizon test files: the wired app and small call helpers.

#![allow(dead_code)]

use serde_json::Value;
use std::path::Path;
use std::sync::Arc;
use vx_shell::app::App;

/// Like Python's conftest: Microsoft sign-in off unless a test turns it on, and never the real keychain.
pub fn app(home: &Path) -> App {
    std::env::set_var("VORTEX_MS_LOGIN", "0");
    std::env::set_var("VORTEXMC_TOKEN_STORE", "memory");
    App::build(vx_core::context::AppContext::create(Some(home.to_path_buf())).unwrap())
}

pub fn call(app: &App, method: &str, args: Value) -> Value {
    vx_shell::dispatch::dispatch(&app.registry, method, args.as_array().unwrap().clone())
}

/// `data` of a successful call.
pub fn ok(app: &App, method: &str, args: Value) -> Value {
    let r = call(app, method, args);
    assert_eq!(r["ok"], true, "{method}: {r}");
    r["data"].clone()
}

/// The error of a failed call.
pub fn err(app: &App, method: &str, args: Value) -> Value {
    let r = call(app, method, args);
    assert_eq!(r["ok"], false, "{method} should fail: {r}");
    r["error"].clone()
}

pub fn wait(app: &App, task: &Value) -> Arc<vx_core::tasks::Task> {
    let t = app.ctx.tasks.get(task["id"].as_str().unwrap()).unwrap();
    for _ in 0..1200 {
        if t.finished() {
            return t;
        }
        std::thread::sleep(std::time::Duration::from_millis(25));
    }
    panic!("task never finished");
}

/// A Python-script program the tests run.
pub fn script(path: &Path, body: &str) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, body).unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755)).unwrap();
    }
}

pub const BASE: &str = "nightly-2026-11-03-abc1234";
pub const A: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
pub const B: &str = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";
pub const MIX: &str = "cccccccccccccccccccccccccccccccccccccccc";

/// horizonmodsfx.URL
pub fn url(mod_id: &str, version: &str) -> String {
    format!("https://github.com/horizon-rust/horizon-mods/releases/download/{mod_id}-{version}/{mod_id}-{version}.hnmod")
}

