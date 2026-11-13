//! The application object: context, services and the bridge registry. `build` wires every crate's handlers.

use crate::taskbar::{Backend, LinuxTaskbar, Taskbar, WindowTaskbar};
use crate::window_ctl::{NullTray, WindowController};
use std::sync::{Arc, Mutex};
use vx_core::bridge::Registry;
use vx_core::context::AppContext;

pub type Hook = Box<dyn Fn() + Send + Sync>;

pub struct App {
    pub ctx: Arc<AppContext>,
    pub registry: Registry,
    pub window: Arc<WindowController>,
    pub taskbar: Arc<Taskbar>,
    /// Run after every settings change (Python's `AppServices.apply_config`).
    pub config_hooks: Arc<Mutex<Vec<Hook>>>,
    /// Extra routes for the UI server (screenshots, icons, mod icons), filled as their services are built.
    pub sources: crate::uiserver::Sources,
    /// The window-taskbar backend on Windows/macOS, attached to the window once it exists.
    pub window_taskbar: Option<Arc<WindowTaskbar>>,
}

impl App {
    pub fn build(ctx: Arc<AppContext>) -> App {
        let launcher = {
            let ctx = ctx.clone();
            Arc::new(move || ctx.config.section("launcher"))
                as Arc<dyn Fn() -> serde_json::Value + Send + Sync>
        };
        let window = WindowController::new(
            &ctx.bus,
            launcher,
            Arc::new(NullTray),
            Arc::new(|| None),
            Arc::new(|_| {
                Err(vx_core::VxError::not_found(
                    "Playing from the tray needs the launch service",
                ))
            }),
        );
        let (backend, window_taskbar): (Arc<dyn Backend>, Option<Arc<WindowTaskbar>>) =
            if cfg!(target_os = "linux") {
                (Arc::new(LinuxTaskbar::default()), None)
            } else {
                let w = Arc::new(WindowTaskbar {
                    ops: Mutex::new(None),
                    name: if cfg!(windows) { "windows" } else { "mac" },
                });
                (w.clone(), Some(w))
            };
        let taskbar = Taskbar::new(&ctx.bus, backend);
        let w = window.clone();
        taskbar.set_title_hook(Arc::new(move |t| w.set_title(t)));
        let mut app = App {
            ctx,
            registry: Registry::new(),
            window,
            taskbar,
            config_hooks: Arc::default(),
            sources: Default::default(),
            window_taskbar,
        };
        let mut reg = Registry::new();
        crate::handlers::register(&mut reg, &app);
        app.registry = reg;
        app
    }
}
