//! `vortexmc`: build the context, serve the UI, open the window (main.py).

// A release build on Windows is a GUI program: no console window behind the launcher.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

use std::process::ExitCode;
use std::sync::Arc;
use vx_core::context::AppContext;
use vx_core::release_info::APP_NAME;
use vx_shell::app::App;
use vx_shell::boot;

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
    // Panics are logged and leave a crash file in the logs folder (see `crash`).
    vx_shell::crash::install(&ctx.paths.logs_dir());
    // `--native` is still accepted (old shortcuts), the native window is the only window now.
    #[cfg(feature = "native")]
    let single = match vx_shell::native::claim(&ctx, &cli) {
        vx_shell::native::Claim::Second => return ExitCode::SUCCESS,
        vx_shell::native::Claim::First(l) => Some(l),
        vx_shell::native::Claim::Unprotected => None,
    };
    tracing::info!(target: "vortexmc", "{APP_NAME} {} starting", vx_core::release_info::VERSION);
    let rt = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(4) // the default is one per core (24 here), each with its own malloc arena and stack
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
