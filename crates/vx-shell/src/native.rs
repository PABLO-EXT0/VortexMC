//! The window: backend, window controller, tray hooks, window state and housekeeping around the Slint window of `vx-ui-slint`.
//! The bridge is called in-process (no localhost server): `dispatch::dispatch` on plain threads, events straight from the bus.

use crate::app::App;
use crate::boot::{self, Cli, MIN_SIZE};
use crate::dispatch;
use crate::window_ctl::WindowOps;
use crate::window_state::{WindowState, SAVE_DELAY};
use std::net::TcpListener;
use std::process::ExitCode;
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex};
use std::time::Instant;
use vx_core::context::AppContext;
use vx_core::release_info::APP_NAME;
use vx_ui_bridge::{Bridge, CallFn};
use vx_ui_core::host::{NativeHost, Placement, WindowCmd, WindowEvent};

const PAGE_ROUTES: &[(&str, &str)] = &[
    (vx_ui_home::ROUTE_ID, vx_ui_home::ROUTE_TITLE),
    (vx_ui_discover::ROUTE_ID, vx_ui_discover::ROUTE_TITLE),
    (vx_ui_instances::ROUTE_ID, vx_ui_instances::ROUTE_TITLE),
    (vx_ui_skin::ROUTE_ID, vx_ui_skin::ROUTE_TITLE),
    (vx_ui_accounts::ROUTE_ID, vx_ui_accounts::ROUTE_TITLE),
    (vx_ui_horizon::ROUTE_ID, vx_ui_horizon::ROUTE_TITLE),
    ("panels", "Panels"),
    (vx_ui_settings::ROUTE_ID, vx_ui_settings::ROUTE_TITLE),
    (vx_ui_downloads::ROUTE_ID, vx_ui_downloads::ROUTE_TITLE),
    (
        vx_ui_notifications::ROUTE_ID,
        vx_ui_notifications::ROUTE_TITLE,
    ),
    (vx_ui_trash::ROUTE_ID, vx_ui_trash::ROUTE_TITLE),
];

fn route_title(id: &str) -> &'static str {
    PAGE_ROUTES
        .iter()
        .find(|(route, _)| *route == id)
        .map_or("Home", |(_, title)| title)
}

/// `WindowOps` over a channel: the controller (any thread) asks, the Slint loop does.
struct ChannelOps(Mutex<Sender<WindowCmd>>);

impl ChannelOps {
    fn send(&self, c: WindowCmd) {
        let _ = self.0.lock().unwrap().send(c); // the window is gone while closing: dropped, like push_event
    }
}

impl WindowOps for ChannelOps {
    fn minimize(&self) {
        self.send(WindowCmd::Minimize)
    }
    fn maximize(&self) {
        self.send(WindowCmd::Maximize)
    }
    fn restore(&self) {
        self.send(WindowCmd::Restore)
    }
    fn hide(&self) {
        self.send(WindowCmd::Hide)
    }
    fn show(&self) {
        self.send(WindowCmd::Show)
    }
    fn close(&self) {
        self.send(WindowCmd::Close)
    }
    fn destroy(&self) {
        self.send(WindowCmd::Destroy)
    }
    fn resize(&self, w: i64, h: i64) {
        self.send(WindowCmd::Resize(w, h))
    }
    fn set_title(&self, t: &str) {
        self.send(WindowCmd::Title(t.to_string()))
    }
    fn set_progress(&self, state: &str, fraction: f64) {
        self.send(WindowCmd::Progress(state.to_string(), fraction))
    }
    fn ask_close(&self, local: bool, horizon: bool, games: bool) {
        self.send(WindowCmd::AskClose(vx_ui_core::host::CloseAsk {
            local,
            horizon,
            games,
        }))
    }
}

pub enum Claim {
    /// This copy runs. The listener serves later copies.
    First(TcpListener),
    /// Another copy was told to come to the front: exit quietly.
    Second,
    /// The port is held by something that does not answer: run without single-instance protection.
    Unprotected,
}

/// Before anything heavy starts: one copy per data folder (and the link argument is passed on).
pub fn claim(ctx: &AppContext, cli: &Cli) -> Claim {
    let port = vx_ui_core::single::port_for(&ctx.paths.root);
    match vx_ui_core::single::claim(port, cli.link.as_deref(), std::time::Duration::from_secs(5)) {
        Ok(vx_ui_core::single::Role::First(l)) => Claim::First(l),
        Ok(vx_ui_core::single::Role::Second) => Claim::Second,
        Err(e) => {
            tracing::warn!("single-instance check failed: {e}");
            Claim::Unprotected
        }
    }
}

/// The file behind `appearance.wallpaper`. The config holds an id ("lakeside", a user wallpaper's id), so it is
/// looked up in the wallpaper list. A value that is already an existing file is taken as a path.
fn configured_wallpaper(ctx: &Arc<AppContext>) -> Option<std::path::PathBuf> {
    let value = ctx.config.get()["appearance"]["wallpaper"]
        .as_str()?
        .to_string();
    let appearance = vx_home::appearance::Appearance::new(ctx.clone());
    let listed = appearance.list_wallpapers().ok()?;
    let row = listed["wallpapers"]
        .as_array()?
        .iter()
        .find(|row| row["id"].as_str() == Some(value.as_str()))?;
    let path = std::path::PathBuf::from(row["path"].as_str()?);
    if path.is_file() {
        return Some(path);
    }
    let direct = std::path::PathBuf::from(&value);
    direct.is_file().then_some(direct)
}

/// The saved window spot, unchecked (the window keeps it only when a monitor still holds it).
fn saved_spot(window: &serde_json::Value) -> Option<(i64, i64)> {
    let (x, y) = (window["x"].as_i64()?, window["y"].as_i64()?);
    let unknown = vx_core::config::rules::NO_POSITION;
    (x != unknown && y != unknown).then_some((x, y))
}

pub fn run(
    cli: &Cli,
    ctx: Arc<AppContext>,
    app: Arc<App>,
    rt: tokio::runtime::Runtime,
    started: Instant,
    single: Option<TcpListener>,
) -> ExitCode {
    boot::adopt_title_bar(&ctx.config, &ctx.paths.root, cfg!(windows));
    let cfg = ctx.config.get();
    let ui = cfg["ui"].clone();
    let place = boot::placement(&cfg["window"], &[], MIN_SIZE); // monitors are not known before the window exists
    let frameless = boot::frameless(&ui);
    let match_accent = cfg["appearance"]["wallpaper_match_accent"]
        .as_bool()
        .unwrap_or(true);
    let splash = !(cli.no_splash || cli.link.is_some())
        && vx_core::bridge::truthy(&ui["splash"])
        && !vx_core::bridge::truthy(&ui["lite"])
        && !vx_core::bridge::truthy(&ui["reduced_motion"]);

    let reg = app.registry.clone();
    // The webview shell runs each call inside the runtime (`spawn_blocking`); here calls arrive on plain threads, so each enters the
    // runtime first: handlers that fetch (release notes, registries, updates) need its reactor ("there is no reactor running").
    let rt_handle = rt.handle().clone();
    let call: CallFn = Arc::new(move |m, a| {
        let _in_runtime = rt_handle.enter();
        dispatch::dispatch(&reg, m, a)
    });
    let methods: Vec<String> = app.registry.names().into_iter().map(String::from).collect();
    let bridge = Bridge::new(call, Arc::new(ctx.bus.clone()), methods);

    let (tx, rx) = std::sync::mpsc::channel();
    let ops: Arc<dyn WindowOps> = Arc::new(ChannelOps(Mutex::new(tx)));
    app.window.attach(ops.clone(), place.maximized);
    if let Some(wt) = &app.window_taskbar {
        *wt.ops.lock().unwrap() = Some(ops);
    }

    let save_ctx = ctx.clone();
    let state = WindowState::new(
        place.maximized,
        Arc::new(move |patch| {
            if let Err(e) = save_ctx.config.update(patch) {
                tracing::error!("Could not save the window position: {}", e.message);
            }
        }),
        SAVE_DELAY,
    );
    // maximize/minimize bookkeeping of the webview loop, fed by the window's size reports
    let track = Mutex::new((place.maximized, false));
    let (ev_state, ev_app) = (state.clone(), app.clone());
    let on_event: Arc<dyn Fn(WindowEvent) + Send + Sync> = Arc::new(move |e| match e {
        WindowEvent::Resized {
            width,
            height,
            maximized,
            minimized,
        } => {
            let mut t = track.lock().unwrap();
            let (was_max, was_min) = *t;
            if minimized && !was_min {
                ev_state.minimized();
            } else if maximized && !was_max {
                ev_state.maximized();
                ev_app.window.mark_maximized(true);
            } else if (was_min && !minimized) || (was_max && !maximized) {
                ev_state.restored();
                if was_max && !maximized {
                    ev_app.window.mark_maximized(false);
                }
            }
            *t = (maximized, minimized);
            ev_state.resized(width, height);
        }
        WindowEvent::Moved { x, y } => ev_state.moved(x, y),
    });
    let (close_app, close_state) = (app.clone(), state.clone());
    let on_close_request: Arc<dyn Fn() -> bool + Send + Sync> = Arc::new(move || {
        let quit = close_app.window.on_closing();
        if !quit {
            return false;
        }
        // A close the user picks (not a quit) with servers or games running asks first; the answer comes back as `on_close_answer`.
        if !close_app.window.quitting() {
            let (local, horizon) = close_app.running_servers();
            let games = close_app.launch.launcher.any_running();
            if local || horizon || games {
                close_app.window.ask_close(local, horizon, games);
                return false;
            }
        }
        close_state.flush();
        true
    });
    let answer_app = app.clone();
    let on_close_answer: Arc<dyn Fn(&str) + Send + Sync> = Arc::new(move |choice: &str| {
        let (app, stop) = (answer_app.clone(), choice == "stop");
        // Stopping can take the server's grace period: it runs off the UI thread, and quit is safe to ask from any thread.
        std::thread::spawn(move || {
            app.set_keep_games(!stop);
            if stop {
                app.servers
                    .supervisor
                    .stop_all(vx_server::lifecycle::STOP_GRACE);
                if let Err(e) = app.horizon.server.stop() {
                    tracing::warn!(
                        "Could not stop the Horizon server before closing: {}",
                        e.message
                    );
                }
            }
            app.window.quit();
        });
    });
    let ready_app = app.clone();
    let ready_rt = rt.handle().clone();
    let on_ready = Box::new(move || {
        ready_app.taskbar.start();
        crate::dialogs::install(&ready_app); // the pickers exist only now that there is a window
        for h in ready_app.config_hooks.lock().unwrap().iter() {
            h(); // tray and Discord presence follow their settings at once
        }
        let _in_runtime = ready_rt.enter(); // the housekeeping thread joins this runtime
        ready_app.housekeeping();
    });
    let (exit_app, exit_state) = (app.clone(), state);
    let on_exit = Box::new(move || {
        exit_state.flush();
        exit_app.stop();
        tracing::info!(target: "vortexmc", "{APP_NAME} exited");
    });

    let host = NativeHost {
        bridge,
        ui,
        placement: Placement {
            width: place.width,
            height: place.height,
            maximized: place.maximized,
            // The monitors are not known yet: the window checks the saved spot once it exists.
            position: saved_spot(&cfg["window"]),
        },
        splash,
        frameless,
        match_accent,
        wallpaper: configured_wallpaper(&ctx),
        link: cli.link.clone(),
        data_dir: ctx.paths.root.clone(),
        started,
        commands: rx,
        on_event,
        on_close_request,
        on_close_answer,
        on_ready,
        icons: Some({
            let cache = Arc::new(vx_net::icon_cache::IconCache::new(
                ctx.paths.cache_dir().join("icons"),
            ));
            Arc::new(move |url: &str| cache.get(url).map(|(path, _)| path))
        }),
        on_exit,
        single,
    };
    let _rt = rt; // handlers that need async I/O reach the runtime through vx_net's own handle; keep it alive
    tracing::debug!(
        initial_route = route_title("home"),
        page_count = PAGE_ROUTES.len(),
        "registered native UI routes"
    );
    let page_bridge = host.bridge.clone();
    let page_icons = host.icons.clone();
    match vx_ui_shell::run(host, move |ui| {
        // The log viewer sheet is window-wide, so it is wired here beside the pages.
        let logs = vx_ui_logs::attach(ui, &page_bridge);
        let pages = vx_ui_pages::attach(ui, page_bridge, page_icons);
        Box::new((pages, logs)) as Box<dyn std::any::Any>
    }) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{APP_NAME} could not open its window: {e}");
            ExitCode::from(1)
        }
    }
}
