//! The webview window (tao + wry): the shell of the webview build, still the default until the cutover. Compiled only with the
//! `gui` feature, so a native-only build carries no webview library.

use std::process::ExitCode;
use std::sync::Arc;
use tao::dpi::{LogicalPosition, LogicalSize};
use tao::event::{Event, WindowEvent};
use tao::event_loop::{ControlFlow, EventLoopBuilder, EventLoopProxy};
use tao::window::{ProgressBarState, ProgressState, WindowBuilder};
use vx_core::context::AppContext;
use vx_core::release_info::APP_NAME;
use vx_shell::app::App;
use vx_shell::boot::{self, Screen, MIN_SIZE};
use vx_shell::shim::{self, Message};
use vx_shell::window_ctl::WindowOps;
use vx_shell::window_state::{WindowState, SAVE_DELAY};
use vx_shell::{dispatch, uiserver};

enum Cmd {
    Minimize,
    Maximize,
    Restore,
    Hide,
    Show,
    Close,
    Destroy,
    Resize(i64, i64),
    Title(String),
    Progress(String, f64),
}

enum UserEvent {
    Eval(String),
    Drag,
    Window(Cmd),
}

struct ProxyOps(EventLoopProxy<UserEvent>);

impl ProxyOps {
    fn send(&self, c: Cmd) {
        let _ = self.0.send_event(UserEvent::Window(c)); // the loop is gone while closing: dropped like push_event
    }
}

impl WindowOps for ProxyOps {
    fn minimize(&self) {
        self.send(Cmd::Minimize)
    }
    fn maximize(&self) {
        self.send(Cmd::Maximize)
    }
    fn restore(&self) {
        self.send(Cmd::Restore)
    }
    fn hide(&self) {
        self.send(Cmd::Hide)
    }
    fn show(&self) {
        self.send(Cmd::Show)
    }
    fn close(&self) {
        self.send(Cmd::Close)
    }
    fn destroy(&self) {
        self.send(Cmd::Destroy)
    }
    fn resize(&self, w: i64, h: i64) {
        self.send(Cmd::Resize(w, h))
    }
    fn set_title(&self, t: &str) {
        self.send(Cmd::Title(t.to_string()))
    }
    fn set_progress(&self, state: &str, fraction: f64) {
        self.send(Cmd::Progress(state.to_string(), fraction))
    }
}

fn hex_rgba(s: &str) -> (u8, u8, u8, u8) {
    let h = s.trim_start_matches('#');
    let p = |i: usize| u8::from_str_radix(h.get(i..i + 2).unwrap_or("00"), 16).unwrap_or(0);
    (p(0), p(2), p(4), 255)
}

/// Everything after the context and the optional dev bridge: the page server, the window, the event loop.
pub fn run(
    cli: &crate::boot::Cli,
    ctx: Arc<AppContext>,
    app: Arc<App>,
    rt: tokio::runtime::Runtime,
    dev: bool,
    dev_events: Option<vx_core::events::Subscription>,
) -> ExitCode {
    let mut server =
        match uiserver::UiServer::start(rt.handle(), vx_shell::ui_dir(), app.sources.clone()) {
            Ok(s) => s,
            Err(e) => {
                eprintln!("{APP_NAME} could not start its page server: {e}");
                return ExitCode::from(1);
            }
        };
    let _in_runtime = rt.enter(); // the housekeeping thread joins this runtime (downloads and update check need its reactor)
    *app.content.shots_token.lock().unwrap() = server.token.clone();
    if dev && std::env::var("VORTEXMC_DEV_HEADLESS").as_deref() == Ok("1") {
        app.housekeeping();
        println!("{}/index.html", server.base);
        let _ = rt.block_on(tokio::signal::ctrl_c());
        drop(dev_events);
        app.stop();
        server.stop();
        return ExitCode::SUCCESS;
    }
    let cfg = ctx.config.get();
    let ui = cfg["ui"].clone();
    let plain_start = !(cli.no_splash || cli.link.is_some());
    let url = format!(
        "{}/index.html?{}",
        server.base,
        boot::boot_query(&ui, plain_start)
    );

    let event_loop = EventLoopBuilder::<UserEvent>::with_user_event().build();
    let proxy = event_loop.create_proxy();
    let screens: Vec<Screen> = event_loop
        .available_monitors()
        .map(|m| {
            let s = m.scale_factor();
            let p = m.position().to_logical::<f64>(s);
            let z = m.size().to_logical::<f64>(s);
            Screen {
                x: p.x as i64,
                y: p.y as i64,
                width: z.width as i64,
                height: z.height as i64,
            }
        })
        .collect();
    let place = boot::placement(&cfg["window"], &screens, MIN_SIZE);
    let mut wb = WindowBuilder::new()
        .with_title(APP_NAME)
        .with_min_inner_size(LogicalSize::new(MIN_SIZE.0 as f64, MIN_SIZE.1 as f64))
        .with_inner_size(LogicalSize::new(place.width as f64, place.height as f64))
        .with_maximized(place.maximized)
        .with_decorations(!boot::frameless(&ui));
    if let Some((x, y)) = place.position {
        wb = wb.with_position(LogicalPosition::new(x as f64, y as f64));
    }
    let window = match wb.build(&event_loop) {
        Ok(w) => w,
        Err(e) => {
            eprintln!("{APP_NAME} could not open its window: {e}");
            return ExitCode::from(1);
        }
    };

    let ipc_proxy = proxy.clone();
    let (ipc_app, rt_handle) = (app.clone(), rt.handle().clone());
    let builder = wry::WebViewBuilder::new()
        .with_url(&url)
        .with_background_color(hex_rgba(&boot::window_bg(&ui)))
        .with_initialization_script(shim::init_script(&ipc_app.registry.names()))
        .with_devtools(cli.debug)
        .with_ipc_handler(move |req: wry::http::Request<String>| {
            match shim::parse_message(req.body()) {
                Some(Message::Drag) => {
                    let _ = ipc_proxy.send_event(UserEvent::Drag);
                }
                Some(Message::Call { id, method, args }) => {
                    let (p, a) = (ipc_proxy.clone(), ipc_app.clone());
                    // like pywebview: every call on its own worker, never on the UI thread
                    rt_handle.spawn_blocking(move || {
                        let reply = dispatch::dispatch(&a.registry, &method, args);
                        let _ = p.send_event(UserEvent::Eval(shim::reply_script(id, &reply)));
                    });
                }
                None => tracing::debug!("Dropped a malformed bridge message"),
            }
        });
    #[cfg(target_os = "linux")]
    let webview = {
        use tao::platform::unix::WindowExtUnix;
        use wry::WebViewBuilderExtUnix;
        builder.build_gtk(window.default_vbox().expect("gtk box"))
    };
    #[cfg(not(target_os = "linux"))]
    let webview = builder.build(&window);
    let webview = match webview {
        Ok(w) => w,
        Err(e) => {
            eprintln!("{APP_NAME} could not open its window: {e}");
            return ExitCode::from(1);
        }
    };

    let ops: Arc<dyn WindowOps> = Arc::new(ProxyOps(proxy.clone()));
    app.window.attach(ops.clone(), place.maximized);
    if let Some(wt) = &app.window_taskbar {
        *wt.ops.lock().unwrap() = Some(ops.clone());
    }
    app.taskbar.start();
    vx_shell::dialogs::install(&app); // the pickers exist only now that there is a window
    let ev_proxy = proxy.clone();
    let events = ctx.bus.subscribe(
        move |name, data| {
            let _ = ev_proxy.send_event(UserEvent::Eval(shim::event_script(name, data)));
        },
        None,
    );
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
    for h in app.config_hooks.lock().unwrap().iter() {
        h();
    }
    app.housekeeping();

    let mut events = Some(events);
    let (mut was_max, mut was_min) = (place.maximized, false);
    event_loop.run(move |event, _, flow| {
        *flow = ControlFlow::Wait;
        match event {
            Event::UserEvent(UserEvent::Eval(js)) => {
                let _ = webview.evaluate_script(&js);
            }
            Event::UserEvent(UserEvent::Drag) => {
                let _ = window.drag_window();
            }
            Event::UserEvent(UserEvent::Window(cmd)) => match cmd {
                Cmd::Minimize => window.set_minimized(true),
                Cmd::Maximize => window.set_maximized(true),
                Cmd::Restore => {
                    if window.is_minimized() {
                        window.set_minimized(false)
                    } else {
                        window.set_maximized(false)
                    }
                }
                Cmd::Hide => window.set_visible(false),
                Cmd::Show => {
                    window.set_visible(true);
                    window.set_minimized(false);
                    window.set_focus();
                }
                Cmd::Close => {
                    if app.window.on_closing() {
                        state.flush();
                        *flow = ControlFlow::Exit;
                    }
                }
                Cmd::Destroy => {
                    state.flush();
                    *flow = ControlFlow::Exit;
                }
                Cmd::Resize(w, h) => window.set_inner_size(LogicalSize::new(w as f64, h as f64)),
                Cmd::Title(t) => window.set_title(&t),
                Cmd::Progress(s, f) => {
                    let (kind, pct) = vx_shell::taskbar::window_progress(&s, f);
                    window.set_progress_bar(ProgressBarState {
                        progress: Some(pct),
                        state: Some(match kind {
                            "normal" => ProgressState::Normal,
                            "indeterminate" => ProgressState::Indeterminate,
                            "error" => ProgressState::Error,
                            "paused" => ProgressState::Paused,
                            _ => ProgressState::None,
                        }),
                        desktop_filename: None,
                    })
                }
            },
            Event::WindowEvent { event, .. } => match event {
                WindowEvent::CloseRequested => {
                    if app.window.on_closing() {
                        state.flush();
                        *flow = ControlFlow::Exit;
                    }
                }
                WindowEvent::Resized(size) => {
                    let (max, min) = (window.is_maximized(), window.is_minimized());
                    if min && !was_min {
                        state.minimized();
                    } else if max && !was_max {
                        state.maximized();
                        app.window.mark_maximized(true);
                    } else if (was_min && !min) || (was_max && !max) {
                        state.restored();
                        if was_max && !max {
                            app.window.mark_maximized(false);
                        }
                    }
                    (was_max, was_min) = (max, min);
                    let l = size.to_logical::<f64>(window.scale_factor());
                    state.resized(l.width, l.height);
                }
                WindowEvent::Moved(pos) => {
                    let l = pos.to_logical::<f64>(window.scale_factor());
                    state.moved(l.x, l.y);
                }
                _ => {}
            },
            Event::LoopDestroyed => {
                if let Some(e) = events.take() {
                    e.unsubscribe();
                }
                app.stop();
                server.stop();
                tracing::info!(target: "vortexmc", "{APP_NAME} exited");
            }
            _ => {}
        }
    });
}
