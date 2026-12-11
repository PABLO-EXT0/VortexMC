//! Start-up pieces from main.py: the boot query (first paint already themed), window background, frame mode,
//! placement on screens (services/window_state.py) and the command line.

use std::path::Path;

use serde_json::{json, Value};
use vx_core::config::{ConfigStore, DEFAULTS};

/// Window background before the page paints (avoids a white flash). Keep in sync with theme CSS.
pub const WINDOW_BG: &[(&str, &str)] = &[
    ("dark", "#081116"),
    ("light", "#f1f5f8"),
    ("amoled", "#000000"),
    ("glass-dark", "#081116"),
    ("glass-light", "#e6edf2"),
    ("high-contrast", "#000000"),
];
pub const MIN_SIZE: (i64, i64) = (900, 600);
pub const BOOT_LOOK: &[(&str, &str)] = &[
    ("surface_style", "surface"),
    ("tint_hue", "hue"),
    ("tint_strength", "strength"),
    ("warmth", "warmth"),
    ("glass_blur", "gblur"),
    ("glass_opacity", "gopacity"),
    ("glass_sat", "gsat"),
    ("border_strength", "border"),
    ("shadow_strength", "shadow"),
    ("ui_scale", "scale"),
];

/// Python's `str(value)` for the query.
fn qs(v: &Value) -> String {
    vx_core::config::rules::py_str(v)
}

/// `urllib.parse.quote_plus`
pub fn quote_plus(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'_' | b'.' | b'-' | b'~' => {
                out.push(b as char)
            }
            b' ' => out.push('+'),
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

/// Appearance passed in the URL so the first paint is already themed (read by preboot.js).
pub fn boot_query(ui_in: &Value, splash: bool) -> String {
    let mut ui = DEFAULTS["ui"].clone();
    if let Some(m) = ui_in.as_object() {
        for (k, v) in m {
            ui[k.as_str()] = v.clone();
        }
    }
    let mut q: Vec<(String, String)> = Vec::new();
    for key in [
        "theme", "accent", "nav", "density", "radius", "font", "bg_blur", "bg_dim",
    ] {
        q.push((key.into(), qs(&ui[key])));
    }
    let on = |k: &str| vx_core::bridge::truthy(&ui[k]);
    q.push((
        "motion".into(),
        if on("reduced_motion") {
            "reduced"
        } else {
            "full"
        }
        .into(),
    ));
    q.push(("glass".into(), qs(&ui["glass_intensity"])));
    q.push((
        "transparency".into(),
        if on("reduced_transparency") {
            "reduced"
        } else {
            "full"
        }
        .into(),
    ));
    q.push(("lite".into(), if on("lite") { "1" } else { "0" }.into()));
    if ui["layout"] != "vortex" {
        q.push(("layout".into(), qs(&ui["layout"])));
    }
    let show = splash && on("splash") && !on("lite") && !on("reduced_motion");
    q.push(("splash".into(), if show { "1" } else { "0" }.into()));
    if on("bg_image") {
        q.push(("bg_image".into(), qs(&ui["bg_image"])));
    }
    for (key, name) in BOOT_LOOK {
        if ui[*key] != DEFAULTS["ui"][*key] {
            q.push(((*name).into(), qs(&ui[*key])));
        }
    }
    if on("nav_compact") {
        q.push(("rail".into(), "compact".into()));
    }
    if on("title_bar") {
        q.push(("titlebar".into(), "1".into()));
    }
    if on("colors") {
        q.push((
            "colors".into(),
            vx_core::pyjson::dumps(&ui["colors"], vx_core::pyjson::Style::Compact),
        ));
    }
    q.iter()
        .map(|(k, v)| format!("{}={}", quote_plus(k), quote_plus(v)))
        .collect::<Vec<_>>()
        .join("&")
}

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

pub fn window_bg(ui: &Value) -> String {
    if let Some(bg) = ui["colors"]["bg"].as_str().filter(|s| !s.is_empty()) {
        return bg.to_string();
    }
    let theme = ui["theme"].as_str().unwrap_or("dark");
    WINDOW_BG
        .iter()
        .find(|(t, _)| *t == theme)
        .map(|(_, c)| c.to_string())
        .unwrap_or_else(|| "#081116".into())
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
