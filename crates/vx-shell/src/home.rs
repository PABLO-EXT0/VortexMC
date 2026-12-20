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
    "get_home_stats",
    "get_integrations",
    "get_release_notes",
    "check_for_updates",
    "install_update",
    "report_startup",
    "list_wallpapers",
    "add_wallpaper",
    "remove_wallpaper",
    "next_wallpaper",
    "prev_wallpaper",
    "random_wallpaper",
    "current_wallpaper",
    "reset_appearance",
    "list_appearance_presets",
    "save_appearance_preset",
    "apply_appearance_preset",
    "delete_appearance_preset",
    "import_appearance_preset",
    "export_appearance_preset",
    "open_appearance_presets_folder",
    "pick_instance_cover",
];

/// How long the installer has to start before the window closes out of its way.
pub const INSTALLER_QUIT_DELAY: Duration = Duration::from_secs(2);

/// The system folder dialog (None when cancelled). Wired once the window exists; until then choosing is refused.
pub type FolderDialog =
    Arc<dyn Fn() -> vx_core::VxResult<Option<std::path::PathBuf>> + Send + Sync>;
pub type FileDialog = Arc<dyn Fn() -> vx_core::VxResult<Option<std::path::PathBuf>> + Send + Sync>;
pub type SaveDialog =
    Arc<dyn Fn(&str, &str) -> vx_core::VxResult<Option<std::path::PathBuf>> + Send + Sync>;

pub struct Home {
    pub updater: Arc<Updater>,
    pub release_notes: Arc<ReleaseNotes>,
    pub onboarding: vx_home::onboarding::Onboarding,
    pub data_folder: vx_home::data_folder::DataFolder,
    pub pick_folder: std::sync::Mutex<Option<FolderDialog>>,
    pub appearance: Arc<vx_home::appearance::Appearance>,
    pub pick_wallpaper: std::sync::Mutex<Option<FileDialog>>,
    pub pick_cover: std::sync::Mutex<Option<FileDialog>>,
    pub pick_theme: std::sync::Mutex<Option<FileDialog>>,
    pub save_theme: std::sync::Mutex<Option<SaveDialog>>,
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
        let appearance = Arc::new(vx_home::appearance::Appearance::new(app_ctx.clone()));
        appearance.start_rotation();
        Home {
            updater: Arc::new(up),
            release_notes: Arc::new(rn),
            onboarding: vx_home::onboarding::Onboarding {
                ctx: app_ctx.clone(),
                has_data: Box::new(has_data),
            },
            data_folder: vx_home::data_folder::DataFolder::new(&app_ctx.paths.root, None),
            pick_folder: Default::default(),
            appearance,
            pick_wallpaper: Default::default(),
            pick_cover: Default::default(),
            pick_theme: Default::default(),
            save_theme: Default::default(),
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

/// Run a data move (copy, then switch the pointer: DataFolder::switch or reset) in the "Moving your data" task.
/// Returns the task and the folder the data goes to.
fn move_data<F>(
    ctx: &Arc<vx_core::context::AppContext>,
    df: vx_home::data_folder::DataFolder,
    target: std::path::PathBuf,
    step: F,
) -> Value
where
    F: FnOnce(
            &vx_home::data_folder::DataFolder,
            &mut dyn FnMut(u64, u64),
        ) -> vx_core::VxResult<Value>
        + Send
        + 'static,
{
    let shown = target.to_string_lossy().to_string();
    let task = ctx.tasks.start("Moving your data", false, move |t| {
        step(&df, &mut |done, total| {
            let fraction = if total == 0 {
                1.0
            } else {
                done as f64 / total as f64
            };
            t.update(Some(fraction), None, None);
        })
    });
    json!({"task": task.to_value(), "target": shown})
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
    let (h, ctx) = (app.home.clone(), app.ctx.clone());
    reg.add("choose_data_folder", move |_| {
        // ask for a folder with the system dialog; the data moves in a task; null if cancelled
        let pick = h.pick_folder.lock().unwrap().clone().ok_or_else(|| {
            vx_core::VxError::validation("Choosing a folder is not available here.")
        })?;
        match pick()? {
            Some(folder) => {
                let target = h.data_folder.check_pick(&folder)?;
                Ok(move_data(
                    &ctx,
                    h.data_folder.clone(),
                    target.clone(),
                    move |df, p| df.switch(&target, p),
                ))
            }
            None => Ok(Value::Null),
        }
    });
    let (h, ctx) = (app.home.clone(), app.ctx.clone());
    reg.add("reset_data_folder", move |_| {
        if h.data_folder.reset_needs_copy()? {
            let base = h.data_folder.base.clone();
            return Ok(move_data(&ctx, h.data_folder.clone(), base, |df, p| {
                df.reset(p)
            }));
        }
        h.data_folder.reset(&mut |_, _| {})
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
    let (home, content) = (app.home.clone(), app.content.clone());
    reg.add("pick_instance_cover", move |a| {
        let iid = a.str_max(0, "instance_id", 64)?;
        let pick =
            home.pick_cover.lock().unwrap().clone().ok_or_else(|| {
                vx_core::VxError::validation("Image picking is not available here.")
            })?;
        vx_content::bridge::choose_cover(&content, &iid, || pick())
    });
    let service = app.home.appearance.clone();
    reg.add("list_wallpapers", move |_| service.list_wallpapers());
    let (service, home) = (app.home.appearance.clone(), app.home.clone());
    reg.add("add_wallpaper", move |_| {
        let pick =
            home.pick_wallpaper.lock().unwrap().clone().ok_or_else(|| {
                vx_core::VxError::validation("Image picking is not available here.")
            })?;
        match pick()? {
            Some(path) => service.add_wallpaper(&path),
            None => Ok(Value::Null),
        }
    });
    let service = app.home.appearance.clone();
    reg.add("remove_wallpaper", move |a| {
        service.remove_wallpaper(&a.str_max(0, "id", 64)?)
    });
    let service = app.home.appearance.clone();
    reg.add("next_wallpaper", move |_| service.next_wallpaper());
    let service = app.home.appearance.clone();
    reg.add("prev_wallpaper", move |_| service.prev_wallpaper());
    let service = app.home.appearance.clone();
    reg.add("random_wallpaper", move |_| service.random_wallpaper());
    let service = app.home.appearance.clone();
    reg.add("current_wallpaper", move |_| service.current_wallpaper());
    let service = app.home.appearance.clone();
    reg.add("reset_appearance", move |_| service.reset());
    let service = app.home.appearance.clone();
    reg.add("list_appearance_presets", move |_| service.list_presets());
    let service = app.home.appearance.clone();
    reg.add("save_appearance_preset", move |a| {
        service.save_preset(&a.str_max(0, "name", 128)?)
    });
    let service = app.home.appearance.clone();
    reg.add("apply_appearance_preset", move |a| {
        service.apply_preset(&a.str_max(0, "name", 128)?)
    });
    let service = app.home.appearance.clone();
    reg.add("delete_appearance_preset", move |a| {
        service.delete_preset(&a.str_max(0, "name", 128)?)
    });
    let (service, home) = (app.home.appearance.clone(), app.home.clone());
    reg.add("import_appearance_preset", move |_| {
        let pick = home.pick_theme.lock().unwrap().clone().ok_or_else(|| {
            vx_core::VxError::validation("Theme importing is not available here.")
        })?;
        match pick()? {
            Some(path) => service.import_preset(&path),
            None => Ok(Value::Null),
        }
    });
    let (service, home) = (app.home.appearance.clone(), app.home.clone());
    reg.add("export_appearance_preset", move |a| {
        let name = a.str_max(0, "name", 128)?;
        let save = home.save_theme.lock().unwrap().clone().ok_or_else(|| {
            vx_core::VxError::validation("Theme exporting is not available here.")
        })?;
        match save(
            &format!("{}.json", vx_home::appearance::safe_slug_for_export(&name)),
            "JSON theme (*.json)",
        )? {
            Some(path) => service.export_preset(&name, &path),
            None => Ok(Value::Null),
        }
    });
    let service = app.home.appearance.clone();
    reg.add("open_appearance_presets_folder", move |_| {
        service.open_presets_folder()
    });
}
