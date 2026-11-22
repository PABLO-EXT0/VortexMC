//! `vortexmc`: build the context, serve the UI, open the window (main.py).

// A release build on Windows is a GUI program: no console window behind the launcher.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

use std::process::ExitCode;
use std::sync::Arc;
use vx_core::context::AppContext;
use vx_core::release_info::APP_NAME;
use vx_shell::app::App;
use vx_shell::boot;
use vx_shell::{dispatch, uiserver};

#[cfg(feature = "gui")]
mod webview;

/// glibc keeps one malloc arena per thread (up to 8 x cores) and never hands freed pages back: two arenas and a trim after startup
/// cut the idle resident set of the native UI by several MB. No-op elsewhere.
#[cfg(all(target_os = "linux", target_env = "gnu"))]
fn tame_malloc() {
    extern "C" {
        fn mallopt(param: i32, value: i32) -> i32;
        fn malloc_trim(pad: usize) -> i32;
    }
    // SAFETY: plain glibc calls with no pointers; M_ARENA_MAX is -8.
    unsafe {
        mallopt(-8, 2);
    }
    std::thread::spawn(|| {
        for secs in [4, 20, 60] {
            std::thread::sleep(std::time::Duration::from_secs(secs));
            // SAFETY: as above.
            unsafe {
                malloc_trim(0);
            }
        }
    });
}
#[cfg(not(all(target_os = "linux", target_env = "gnu")))]
fn tame_malloc() {}

fn main() -> ExitCode {
    tame_malloc();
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
        .worker_threads(4) // the default is one per core (24 here), each with its own malloc arena and stack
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
    #[cfg(feature = "gui")]
    {
        webview::run(&cli, ctx, app, rt, dev, dev_events)
    }
    #[cfg(not(feature = "gui"))]
    {
        let _ = (dev_events, started);
        eprintln!("{APP_NAME} was built without the webview window; start it with --native.");
        ExitCode::from(1)
    }
}
