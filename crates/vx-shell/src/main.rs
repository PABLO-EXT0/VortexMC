//! `vortexmc`: build the context, serve the UI, open the window (main.py).

// A release build on Windows is a GUI program: no console window behind the launcher.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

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

fn main() -> ExitCode {
    let started = std::time::Instant::now();
    let argv: Vec<String> = std::env::args().collect();
    let cli = match boot::parse_args(&argv) {
        Ok(c) => c,
        Err((code, text)) => {
            if code == 0 {
                println!("{text}")
            } else {
                eprintln!("{text}")
            }
            return ExitCode::from(code as u8);
        }
    };
    if let Some(home) = &cli.home {
        std::env::set_var("VORTEXMC_HOME", home);
    }
    let ctx = match AppContext::create(cli.home.as_ref().map(Into::into)) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("{APP_NAME} could not start: {}", e.message);
            return ExitCode::from(1);
        }
    };
    #[cfg(feature = "native")]
    let single = if cli.native {
        match vx_shell::native::claim(&ctx, &cli) {
            vx_shell::native::Claim::Second => return ExitCode::SUCCESS,
            vx_shell::native::Claim::First(l) => Some(l),
            vx_shell::native::Claim::Unprotected => None,
        }
    } else {
        None
    };
    tracing::info!(target: "vortexmc", "{APP_NAME} {} starting", vx_core::release_info::VERSION);
    let rt = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .thread_name("vx-worker")
        .build()
        .expect("tokio runtime");
    let mut app = App::build(ctx.clone());
    let dev = std::env::var("VORTEXMC_DEV_HTTP_BRIDGE").as_deref() == Ok("1");
    let mut dev_events = None;
    if dev {
        // development / browser tests only: the bridge over HTTP for a plain browser (uiserver::DevBridge)
        let (tx, _) = tokio::sync::broadcast::channel::<String>(256);
        let reg = app.registry.clone();
        let sub_tx = tx.clone();
        dev_events = Some(ctx.bus.subscribe(
            move |name, data| {
                let _ = sub_tx.send(vx_core::pyjson::dumps(
                    &serde_json::json!([name, data]),
                    vx_core::pyjson::Style::Compact,
                ));
            },
            None,
        ));
        app.sources.dev_bridge = Some(uiserver::DevBridge {
            methods: app.registry.names(),
            call: Arc::new(move |m, a| dispatch::dispatch(&reg, &m, a)),
            events: tx,
        });
        tracing::warn!(target: "vortexmc", "Development HTTP bridge is ON (VORTEXMC_DEV_HTTP_BRIDGE=1)");
    }
    let app = Arc::new(app);
    #[cfg(feature = "native")]
    if cli.native {
        return vx_shell::native::run(&cli, ctx, app, rt, started, single);
    }
    #[cfg(not(feature = "native"))]
    if cli.native {
        eprintln!("{APP_NAME} was built without the native window.");
        return ExitCode::from(1);
    }
    let mut server =
        match uiserver::UiServer::start(rt.handle(), vx_shell::ui_dir(), app.sources.clone()) {
            Ok(s) => s,
            Err(e) => {
                eprintln!("{APP_NAME} could not start its page server: {e}");
                return ExitCode::from(1);
            }
        };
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
