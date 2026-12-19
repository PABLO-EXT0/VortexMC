//! Window behaviour around the game (services/window_ctl.py): minimize while playing, close to the tray, the drawn
//! title bar's buttons, tray menu actions. The window is reached through `WindowOps`, so tests use a fake.

use serde_json::{json, Value};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use vx_core::events::EventBus;
use vx_core::{VxError, VxResult};

pub const ACTIVE: &[&str] = &["preparing", "running"];
pub const FRAME_ACTIONS: &[&str] = &["minimize", "maximize", "close"];

/// What the controller asks of the real window. Calls may come from any thread.
pub trait WindowOps: Send + Sync {
    fn minimize(&self);
    fn maximize(&self);
    fn restore(&self);
    fn hide(&self);
    fn show(&self);
    /// Ask the window to close (goes through the close request, so close-to-tray still applies).
    fn close(&self);
    /// Close for good (quit).
    fn destroy(&self);
    fn resize(&self, width: i64, height: i64);
    fn set_title(&self, title: &str);
    fn set_progress(&self, _state: &str, _fraction: f64) {}
    /// Shows the "Stop the server too?" choice for a close that would leave servers running: `local` for a server
    /// this launcher hosts, `horizon` for the Horizon server. `games`: a Minecraft game is running.
    fn ask_close(&self, _local: bool, _horizon: bool, _games: bool) {}
}

/// The tray as the controller sees it (Windows only in Python; `active` is false elsewhere).
pub trait Tray: Send + Sync {
    fn active(&self) -> bool;
    /// Show the icon (`false`: it could not be created). Platforms without a tray say no.
    fn start(&self, _items: TrayItems, _on_open: TrayOpen, _on_select: TraySelect) -> bool {
        false
    }
    fn stop(&self) {}
}
pub type TrayItems = Arc<dyn Fn() -> Vec<(String, String)> + Send + Sync>;
pub type TrayOpen = Arc<dyn Fn() + Send + Sync>;
pub type TraySelect = Arc<dyn Fn(&str) + Send + Sync>;

pub struct NullTray;
impl Tray for NullTray {
    fn active(&self) -> bool {
        false
    }
}

type Settings = Arc<dyn Fn() -> Value + Send + Sync>;
type LastPlayed = Arc<dyn Fn() -> Option<Value> + Send + Sync>;
type Play = Arc<dyn Fn(&str) -> VxResult<()> + Send + Sync>;

struct St {
    window: Option<Arc<dyn WindowOps>>,
    games: HashMap<String, String>,
    tucked: bool,
    quitting: bool,
    maximized: bool,
}

pub struct WindowController {
    settings: Settings,
    tray: Arc<dyn Tray>,
    last: LastPlayed,
    play: Play,
    st: Mutex<St>,
}

/// `tray_win.menu_label`: printable characters, capped, `&` escaped for Win32 menus.
pub fn menu_label(text: &str, limit: usize) -> String {
    let clean: String = text
        .chars()
        .filter(|c| !c.is_control())
        .take(limit)
        .collect();
    clean.replace('&', "&&")
}

impl WindowController {
    pub fn new(
        bus: &EventBus,
        settings: Settings,
        tray: Arc<dyn Tray>,
        last: LastPlayed,
        play: Play,
    ) -> Arc<Self> {
        let me = Arc::new(Self {
            settings,
            tray,
            last,
            play,
            st: Mutex::new(St {
                window: None,
                games: HashMap::new(),
                tucked: false,
                quitting: false,
                maximized: false,
            }),
        });
        let weak = Arc::downgrade(&me);
        bus.subscribe(
            move |_, d| {
                if let Some(c) = weak.upgrade() {
                    c.on_game(d)
                }
            },
            Some("game"),
        );
        me
    }

    pub fn attach(&self, window: Arc<dyn WindowOps>, maximized: bool) {
        let mut s = self.st.lock().unwrap();
        s.window = Some(window);
        s.maximized = maximized;
    }

    /// The window reported maximized / restored.
    pub fn mark_maximized(&self, value: bool) {
        self.st.lock().unwrap().maximized = value;
    }

    /// Quit was asked for (tray Quit, restart): the close is final and no prompt is needed.
    pub fn quitting(&self) -> bool {
        self.st.lock().unwrap().quitting
    }

    /// Shows the close prompt (see `WindowOps::ask_close`).
    pub fn ask_close(&self, local: bool, horizon: bool, games: bool) {
        if let Some(w) = self.window() {
            w.ask_close(local, horizon, games);
        }
    }

    fn window(&self) -> Option<Arc<dyn WindowOps>> {
        self.st.lock().unwrap().window.clone()
    }

    pub fn set_title(&self, title: &str) {
        if let Some(w) = self.window() {
            w.set_title(title);
        }
    }

    fn hide(&self, w: &Arc<dyn WindowOps>) {
        if vx_core::bridge::truthy(&(self.settings)()["tray"]) && self.tray.active() {
            w.hide()
        } else {
            w.minimize()
        }
    }

    pub fn show(&self) {
        if let Some(w) = self.window() {
            // Un-minimizing and focusing is the window's job (`WindowCmd::Show`); a restore here would drop a maximized window's state.
            w.show();
        }
    }

    pub fn quit(&self) {
        let w = {
            let mut s = self.st.lock().unwrap();
            s.quitting = true;
            s.window.clone()
        };
        if let Some(w) = w {
            w.destroy();
        }
    }

    /// minimize | maximize (toggles) | close.
    pub fn frame_action(&self, action: &str) -> VxResult<Value> {
        if !FRAME_ACTIONS.contains(&action) {
            return Err(VxError::validation("Unknown window action."));
        }
        let mut s = self.st.lock().unwrap();
        let Some(w) = s.window.clone() else {
            return Ok(json!({"maximized": false}));
        };
        match action {
            "minimize" => w.minimize(),
            "close" => w.close(),
            _ => {
                s.maximized = !s.maximized;
                if s.maximized {
                    w.maximize()
                } else {
                    w.restore()
                }
            }
        }
        Ok(json!({"maximized": s.maximized}))
    }

    pub fn frame_resize(&self, width: i64, height: i64) -> bool {
        let s = self.st.lock().unwrap();
        match &s.window {
            Some(w) if !s.maximized => {
                w.resize(width, height);
                true
            }
            _ => false,
        }
    }

    /// The close button was pressed. true: let it close; false: it was hidden to the tray instead.
    pub fn on_closing(&self) -> bool {
        let cfg = (self.settings)();
        let quitting = self.st.lock().unwrap().quitting;
        let to_tray = vx_core::bridge::truthy(&cfg["close_to_tray"])
            && vx_core::bridge::truthy(&cfg["tray"])
            && self.tray.active();
        if quitting || !to_tray {
            return true;
        }
        if let Some(w) = self.window() {
            w.hide();
        }
        false
    }

    fn on_game(&self, data: &Value) {
        let (Some(iid), state) = (
            data["instance_id"].as_str(),
            data["state"].as_str().unwrap_or("").to_string(),
        ) else {
            return;
        };
        let (tuck, back, w) = {
            let mut s = self.st.lock().unwrap();
            let Some(w) = s.window.clone() else { return };
            let before = s.games.values().any(|v| ACTIVE.contains(&v.as_str()));
            s.games.insert(iid.to_string(), state.clone());
            if !ACTIVE.contains(&state.as_str()) {
                s.games.remove(iid);
            }
            let active = s.games.values().any(|v| ACTIVE.contains(&v.as_str()));
            let tuck = state == "running"
                && vx_core::bridge::truthy(&(self.settings)()["minimize_on_launch"])
                && !s.tucked;
            let back = s.tucked && (state == "crashed" || (before && !active));
            if tuck {
                s.tucked = true;
            } else if back {
                s.tucked = false;
            }
            (tuck, back, w)
        };
        if tuck {
            self.hide(&w);
        } else if back {
            self.show();
        }
    }

    pub fn tray_items(&self) -> Vec<(String, String)> {
        let mut items = vec![("open".to_string(), "Open VortexMC".to_string())];
        if let Some(last) = (self.last)() {
            items.push((
                format!("play:{}", last["id"].as_str().unwrap_or("")),
                format!(
                    "Play {}",
                    menu_label(last["name"].as_str().unwrap_or(""), 40)
                ),
            ));
        }
        items.push(("-".into(), String::new()));
        items.push(("quit".into(), "Quit".into()));
        items
    }

    pub fn tray_select(self: &Arc<Self>, key: &str) {
        if key == "open" {
            self.show();
        } else if key == "quit" {
            self.quit();
        } else if let Some(id) = key.strip_prefix("play:") {
            let (me, id) = (self.clone(), id.to_string());
            std::thread::spawn(move || {
                if let Err(e) = (me.play)(&id) {
                    tracing::warn!("Could not start the game from the tray: {}", e.message);
                    me.show();
                }
            });
        }
    }
}
