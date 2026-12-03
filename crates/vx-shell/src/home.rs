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
    "get_onboarding",
    "set_onboarding_step",
    "finish_onboarding",
    "restart_onboarding",
    "get_data_folder",
    "choose_data_folder",
    "reset_data_folder",
    "set_custom_skin",
    "clear_custom_skin",
    "get_home_stats",
    "get_integrations",
    "get_release_notes",
    "check_for_updates",
    "install_update",
    "report_startup",
    "pick_appearance_file",
];

/// How long the installer has to start before the window closes out of its way.
pub const INSTALLER_QUIT_DELAY: Duration = Duration::from_secs(2);

/// The system folder dialog (None when cancelled). Wired once the window exists; until then choosing is refused.
pub type FolderDialog =
    Arc<dyn Fn() -> vx_core::VxResult<Option<std::path::PathBuf>> + Send + Sync>;

/// The system open-file dialog for the given file types (None when cancelled), wired like `FolderDialog`.
pub type FileDialog =
    Arc<dyn Fn(&[&str]) -> vx_core::VxResult<Option<std::path::PathBuf>> + Send + Sync>;

pub struct Home {
    pub updater: Arc<Updater>,
    pub release_notes: Arc<ReleaseNotes>,
    pub onboarding: vx_home::onboarding::Onboarding,
    pub data_folder: vx_home::data_folder::DataFolder,
    pub pick_folder: std::sync::Mutex<Option<FolderDialog>>,
    pub pick_file: std::sync::Mutex<Option<FileDialog>>,
}

impl Home {
    pub fn new(
        app_ctx: &Arc<vx_core::context::AppContext>,
        busy: impl Fn() -> bool + Send + Sync + 'static,
        has_data: impl Fn() -> bool + Send + Sync + 'static,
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
            onboarding: vx_home::onboarding::Onboarding {
                ctx: app_ctx.clone(),
                has_data: Box::new(has_data),
            },
            data_folder: vx_home::data_folder::DataFolder::new(&app_ctx.paths.root, None),
            pick_folder: Default::default(),
            pick_file: Default::default(),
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
    let h = app.home.clone();
    reg.add("get_onboarding", move |_| h.onboarding.view());
    let h = app.home.clone();
    reg.add("set_onboarding_step", move |a| {
        h.onboarding
            .set_step(&require_str(a.get(0), "step", 16, false)?)
    });
    let h = app.home.clone();
    reg.add("finish_onboarding", move |a| {
        h.onboarding.finish(a.get(0) == &json!(true))
    });
    let h = app.home.clone();
    reg.add("restart_onboarding", move |_| h.onboarding.restart());
    let h = app.home.clone();
    reg.add("get_data_folder", move |_| Ok(h.data_folder.view()));
    let h = app.home.clone();
    reg.add("choose_data_folder", move |_| {
        // ask for a folder with the system dialog and use it from the next start; null if cancelled
        let pick = h.pick_folder.lock().unwrap().clone().ok_or_else(|| {
            vx_core::VxError::validation("Choosing a folder is not available here.")
        })?;
        match pick()? {
            Some(folder) => h.data_folder.apply(&folder),
            None => Ok(Value::Null),
        }
    });
    let h = app.home.clone();
    reg.add("pick_appearance_file", move |a| {
        // a theme or background picture chosen in the system dialog: its path, or null if cancelled
        let kind = require_str(a.get(0), "kind", 16, false)?;
        let types = crate::dialogs::appearance_types(&kind)
            .ok_or_else(|| vx_core::VxError::validation("Unknown file kind"))?;
        let pick = h.pick_file.lock().unwrap().clone().ok_or_else(|| {
            vx_core::VxError::validation("Choosing a file is not available here.")
        })?;
        Ok(pick(types)?.map_or(Value::Null, |p| json!(p.to_string_lossy())))
    });
    let h = app.home.clone();
    reg.add("reset_data_folder", move |_| h.data_folder.reset());
    let (ctx, store) = (app.ctx.clone(), app.content.content.store.clone());
    let _ = store; // read per instance below
    let c = app.ctx.clone();
    reg.add("set_custom_skin", move |a| {
        let kind = require_str(a.get(0), "kind", 8, false)?;
        let name =
            vx_home::home_media::save_skin_file(&c.paths.backgrounds_dir(), &kind, a.get(1))?;
        let key = vx_home::home_media::file_key(&kind).unwrap_or("skin_file");
        let config = c.config.update(&json!({"ui": {key: name}}))?;
        vx_home::bridge::tidy(&c, &config);
        Ok(config)
    });
    let c = app.ctx.clone();
    reg.add("clear_custom_skin", move |a| {
        let kind = require_str(a.get(0), "kind", 8, false)?;
        let key = vx_home::home_media::file_key(&kind)
            .ok_or_else(|| vx_core::VxError::validation("Unknown skin file kind"))?;
        let config = c.config.update(&json!({"ui": {key: ""}}))?;
        vx_home::bridge::tidy(&c, &config);
        Ok(config)
    });
    let (instances, store) = (
        app.launch.instances.clone(),
        app.content.content.store.clone(),
    );
    reg.add("get_home_stats", move |_| {
        let (found, _) = instances.list();
        let mut stats = vx_home::home_media::home_stats(&found, &|i| {
            store.read(i["id"].as_str()?).ok().map(|m| m.len() as i64)
        });
        stats["recent_play"] = json!(instances.recent_play());
        Ok(stats)
    });
    let _ = ctx;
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
