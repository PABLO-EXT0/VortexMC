//! Start-up pieces from main.py: frame mode, placement on screens (services/window_state.py) and the command line.

use std::path::Path;

use serde_json::{json, Value};
use vx_core::config::ConfigStore;

pub const MIN_SIZE: (i64, i64) = (960, 600);

/// The drawn title bar replaces the system one (`frameless`); only `.pywebview-drag-region` moves the window.
pub fn frameless(ui: &Value) -> bool {
    vx_core::bridge::truthy(&ui["title_bar"])
}

/// Windows draws its own title bar by default. Settings saved before that hold `title_bar: false`, so turn it on once;
/// the marker file keeps a later "off" off.
pub fn adopt_title_bar(config: &ConfigStore, data_dir: &Path, windows: bool) {
    let marker = data_dir.join("title_bar_default");
    if !windows || marker.exists() {
        return;
    }
    if !frameless(&config.section("ui")) {
        if let Err(e) = config.update(&json!({"ui": {"title_bar": true}})) {
            tracing::warn!("Could not turn the drawn title bar on: {}", e.message);
            return;
        }
    }
    if let Err(e) = std::fs::write(&marker, b"") {
        tracing::warn!("Could not remember the title bar upgrade: {e}");
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Screen {
    pub x: i64,
    pub y: i64,
    pub width: i64,
    pub height: i64,
}

pub const GRAB_W: i64 = 120;
pub const GRAB_H: i64 = 48;

fn on_screen(x: i64, y: i64, s: &Screen) -> bool {
    s.x <= x && x + GRAB_W <= s.x + s.width && s.y <= y && y + GRAB_H <= s.y + s.height
}

#[derive(Debug, Clone, PartialEq)]
pub struct Placement {
    pub width: i64,
    pub height: i64,
    pub maximized: bool,
    pub position: Option<(i64, i64)>,
}

/// Window arguments from the saved state. An unknown or unreachable spot leaves x/y to the OS.
pub fn placement(saved: &Value, screens: &[Screen], min: (i64, i64)) -> Placement {
    let g = |k: &str| saved[k].as_i64().unwrap_or(0);
    let (mut width, mut height, x, y) = (g("width"), g("height"), g("x"), g("y"));
    let known =
        x != vx_core::config::rules::NO_POSITION && y != vx_core::config::rules::NO_POSITION;
    let home = screens.iter().find(|s| known && on_screen(x, y, s));
    if let Some(fit) = home.or(screens.first()) {
        width = min.0.max(width.min(fit.width));
        height = min.1.max(height.min(fit.height));
    }
    Placement {
        width,
        height,
        maximized: vx_core::bridge::truthy(&saved["maximized"]),
        position: home.map(|_| (x, y)),
    }
}

/// Windows opens maximized on every start (the taskbar stays visible). Elsewhere the saved state decides.
pub fn open_maximized(saved: bool, windows: bool) -> bool {
    windows || saved
}

/// The command line (argparse in main.py).
#[derive(Debug, Default, Clone, PartialEq)]
pub struct Cli {
    pub debug: bool,
    pub home: Option<String>,
    pub no_splash: bool,
    /// Accepted and ignored: the native window is the only window (old shortcuts pass it).
    pub native: bool,
    pub link: Option<String>,
}

pub const USAGE: &str =
    "usage: vortexmc [-h] [--debug] [--home PATH] [--no-splash] [--native] [link]";

/// Err((exit code, text to print)) for --help (0) and for usage errors (2), like argparse.
pub fn parse_args(argv: &[String]) -> Result<Cli, (i32, String)> {
    let mut cli = Cli::default();
    let mut it = argv.iter().skip(1).peekable();
    let mut extra = Vec::new();
    let err = |m: String| Err((2, format!("{USAGE}\nvortexmc: error: {m}")));
    while let Some(a) = it.next() {
        match a.as_str() {
            "-h" | "--help" => {
                return Err((0, format!(
                    "{USAGE}\n\n{} {}\n\npositional arguments:\n  link         a vortexmc:// link (reserved for deep links: for now it only skips the splash)\n\noptions:\n  -h, --help   show this help message and exit\n  --debug      verbose logging\n  --home PATH  data directory (default: per-OS location)\n  --no-splash  skip the start-up splash screen\n  --native     accepted, ignored (the native window is the default)",
                    vx_core::release_info::APP_NAME, vx_core::release_info::VERSION
                )))
            }
            "--debug" => cli.debug = true,
            "--no-splash" => cli.no_splash = true,
            "--native" => cli.native = true,
            "--home" => match it.next() {
                Some(v) => cli.home = Some(v.clone()),
                None => return err("argument --home: expected one argument".into()),
            },
            s if s.starts_with("--home=") => cli.home = Some(s[7..].to_string()),
            s if s.starts_with('-') && s.len() > 1 => extra.push(s.to_string()),
            s => {
                if cli.link.is_none() {
                    cli.link = Some(s.to_string())
                } else {
                    extra.push(s.to_string())
                }
            }
        }
    }
    if !extra.is_empty() {
        return err(format!("unrecognized arguments: {}", extra.join(" ")));
    }
    Ok(cli)
}
