//! The launcher-level bridge methods of api_app.py that need the updater and release notes: `get_integrations`,
//! `get_release_notes`, `check_for_updates`, `install_update`, `report_startup` (the window ones live in handlers.rs).

use crate::app::App;
use serde_json::{json, Value};
use std::sync::Arc;
use std::time::Duration;
use vx_core::bridge::{require_dict, require_str, Registry};
use vx_core::tasks::Task;
use vx_home::release_notes::ReleaseNotes;
use vx_home::updater::Updater;

pub const METHODS: &[&str] = &[
    "get_integrations",
    "get_release_notes",
    "check_for_updates",
    "install_update",
    "report_startup",
];

/// How long the installer has to start before the window closes out of its way.
pub const INSTALLER_QUIT_DELAY: Duration = Duration::from_secs(2);

pub struct Home {
    pub updater: Arc<Updater>,
    pub release_notes: Arc<ReleaseNotes>,
}

impl Home {
    pub fn new(
        app_ctx: &Arc<vx_core::context::AppContext>,
        busy: impl Fn() -> bool + Send + Sync + 'static,
    ) -> Home {
        let dir = app_ctx.paths.updates_dir();
        let mut up = Updater::new(&dir, app_ctx.bus.clone());
        up.busy = Box::new(busy);
        let mut rn = ReleaseNotes::new(&dir);
        let c = app_ctx.clone();
        rn.enabled = Box::new(move || {
            vx_core::bridge::truthy(&c.config.section("launcher")["check_updates"])
        });
        Home {
            updater: Arc::new(up),
            release_notes: Arc::new(rn),
        }
    }

    /// The automatic check (Python's `_auto_check`): only when the player kept "check for updates" on.
    pub fn auto_check(&self, ctx: &vx_core::context::AppContext) {
        if vx_core::bridge::truthy(&ctx.config.section("launcher")["check_updates"]) {
            self.updater.check(false);
        }
    }
}

pub fn install_update(
    up: Arc<Updater>,
    ctx: &Arc<vx_core::context::AppContext>,
    win: Arc<crate::window_ctl::WindowController>,
) -> Arc<Task> {
    let bus = ctx.bus.clone();
    ctx.tasks.start("Updating VortexMC", true, move |t| {
        let result = up.install(t)?;
        bus.emit("update_result", result.clone());
        if result["result"] == "installer_started" {
            // the installer replaces our files: get out of its way
            std::thread::spawn(move || {
                std::thread::sleep(INSTALLER_QUIT_DELAY);
                win.quit();
            });
        }
        Ok(result)
    })
}

pub fn register(reg: &mut Registry, app: &App) {
    let (home, presence, taskbar, tray) = (
        app.home.clone(),
        app.presence.clone(),
        app.taskbar.clone(),
        app.tray.clone(),
    );
    reg.add("get_integrations", move |_| {
        Ok(json!({"discord": presence.status(),
            "tray": {"supported": crate::tray_win::supported(), "active": tray.active()},
            "update": home.updater.status(), "taskbar": taskbar.status()}))
    });
    let home = app.home.clone();
    reg.add("get_release_notes", move |a| {
        Ok(home
            .release_notes
            .get(&require_str(a.get(0), "version", 32, false)?)
            .unwrap_or(Value::Null))
    });
    let home = app.home.clone();
    reg.add("check_for_updates", move |_| Ok(home.updater.check(true)));
    let (home, ctx, win) = (app.home.clone(), app.ctx.clone(), app.window.clone());
    reg.add("install_update", move |_| {
        Ok(install_update(home.updater.clone(), &ctx, win.clone()).to_value())
    });
    let ctx = app.ctx.clone();
    reg.add("report_startup", move |a| {
        let marks = Value::Object(require_dict(a.get(0), "marks")?);
        Ok(vx_home::startup_log::record(
            &ctx.paths.root.join("startup.json"),
            &marks,
        ))
    });
}
