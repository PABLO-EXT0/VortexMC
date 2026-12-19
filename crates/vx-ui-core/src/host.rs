//! What the shell that owns the process (vx-shell) gives the native window, and what the window asks back. vx-ui
//! does not depend on vx-shell (that would make a cycle: the `vortexmc` binary lives there), so the contract is
//! plain data and closures.

use serde_json::Value;
use std::net::TcpListener;
use std::path::PathBuf;
use std::sync::mpsc::Receiver;
use std::sync::Arc;
use std::time::Instant;
use vx_ui_bridge::Bridge;

/// Resolves a project picture URL to the launcher's cached file.
pub type IconResolver = Arc<dyn Fn(&str) -> Option<PathBuf> + Send + Sync>;

/// Window operations the backend's `WindowController` asks for (`WindowOps` in vx-shell), from any thread.
#[derive(Debug, Clone, PartialEq)]
pub enum WindowCmd {
    /// The launcher was asked to close while servers run: show the "Stop the server too?" choice.
    AskClose(CloseAsk),
    Minimize,
    Maximize,
    Restore,
    Hide,
    Show,
    /// Ask the window to close (goes through the close request, so close-to-tray still applies).
    Close,
    /// Close for good (quit).
    Destroy,
    Resize(i64, i64),
    Title(String),
    Progress(String, f64),
}

/// What closing the launcher would leave running. `local`: a server this launcher hosts (it stops with the launcher).
/// `horizon`: the Horizon dedicated server (it can keep running on its own).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct CloseAsk {
    pub local: bool,
    pub horizon: bool,
    /// a Minecraft game this launcher started is running; it can keep running after the launcher closes
    pub games: bool,
}

/// What the window reports (logical pixels), for `WindowState` and the controller.
#[derive(Debug, Clone, PartialEq)]
pub enum WindowEvent {
    Resized {
        width: f64,
        height: f64,
        maximized: bool,
        minimized: bool,
    },
    Moved {
        x: f64,
        y: f64,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct Placement {
    pub width: i64,
    pub height: i64,
    pub maximized: bool,
    pub position: Option<(i64, i64)>,
}

pub struct NativeHost {
    pub bridge: Bridge,
    /// `config.ui` as the app starts.
    pub ui: Value,
    pub placement: Placement,
    /// The splash is wanted (boot_query's rule: setting on, not Lite, not reduced motion, no link, no --no-splash).
    pub splash: bool,
    /// The drawn title bar replaces the system one.
    pub frameless: bool,
    /// `appearance.wallpaper_match_accent`: the wallpaper's accent is applied only when this is on.
    pub match_accent: bool,
    /// The configured wallpaper as a file (`appearance.wallpaper` resolved from its id). None: the default backdrop.
    pub wallpaper: Option<std::path::PathBuf>,
    /// The `vortexmc://` link argument (reserved: today it only skips the splash).
    pub link: Option<String>,
    pub data_dir: PathBuf,
    /// Process start, for the start-up marks.
    pub started: Instant,
    pub commands: Receiver<WindowCmd>,
    pub on_event: Arc<dyn Fn(WindowEvent) + Send + Sync>,
    /// The window asked to close. true: quit now; false: the controller hid it (close to tray).
    pub on_close_request: Arc<dyn Fn() -> bool + Send + Sync>,
    /// The user answered the close prompt: "stop" (stop the servers, then close) or "keep" (close, the Horizon
    /// server keeps running). Cancel never reaches here.
    pub on_close_answer: Arc<dyn Fn(&str) + Send + Sync>,
    /// The window is up: attach the controller, start housekeeping, the taskbar, the config hooks.
    pub on_ready: Box<dyn FnOnce() + Send>,
    /// Project pictures: an https URL to the launcher's own cached file (`vx_net::icon_cache`), fetched at most once.
    pub icons: Option<IconResolver>,
    /// Runs once after the event loop ends, before the process exits (flush window state, stop services).
    pub on_exit: Box<dyn FnOnce() + Send>,
    /// The single-instance listener this copy holds (see `single`).
    pub single: Option<TcpListener>,
}
