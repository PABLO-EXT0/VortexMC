//! `vortexmc`: build the context, serve the UI, open the window (main.py).

// A release build on Windows is a GUI program: no console window behind the launcher.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

use std::process::ExitCode;
use std::sync::Arc;
use vx_core::context::AppContext;
use vx_core::release_info::APP_NAME;
use vx_shell::app::App;
use vx_shell::boot;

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
    // `--native` is still accepted (old shortcuts), the native window is the only window now.
    #[cfg(feature = "native")]
    let single = match vx_shell::native::claim(&ctx, &cli) {
        vx_shell::native::Claim::Second => return ExitCode::SUCCESS,
        vx_shell::native::Claim::First(l) => Some(l),
        vx_shell::native::Claim::Unprotected => None,
    };
    tracing::info!(target: "vortexmc", "{APP_NAME} {} starting", vx_core::release_info::VERSION);
    let rt = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .thread_name("vx-worker")
        .build()
        .expect("tokio runtime");
    let app = Arc::new(App::build(ctx.clone()));
    #[cfg(feature = "native")]
    {
        vx_shell::native::run(&cli, ctx, app, rt, started, single)
    }
    #[cfg(not(feature = "native"))]
    {
        let _ = (ctx, app, rt, started);
        eprintln!("{APP_NAME} was built without its window (the `native` feature).");
        ExitCode::from(1)
    }
}
