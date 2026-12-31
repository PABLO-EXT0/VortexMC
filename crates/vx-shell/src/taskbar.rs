//! Taskbar / dock progress (services/taskbar.py, taskbar_linux.py): the mean of running tasks that report progress,
//! indeterminate without a number, a short red flash when the last task failed. Launch tasks (with a `step`) are left
//! out. Linux sends the Unity LauncherEntry D-Bus signal through `gdbus`; Windows and macOS go through the window.

use serde_json::{json, Value};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use vx_core::events::EventBus;

pub const ERROR_FLASH: Duration = Duration::from_secs(4);

pub trait Backend: Send + Sync {
    fn name(&self) -> &'static str;
    fn active(&self) -> bool;
    fn start(&self) -> bool;
    fn set(&self, state: &str, fraction: f64);
    fn stop(&self);
}

/// The Unity LauncherEntry signal via `gdbus` (Python's LinuxTaskbar, same argument list).
/// (last wish sent: visible, value in hundredths; when it was sent)
type Sent = (Option<(bool, i64)>, Option<Instant>);

pub struct LinuxTaskbar {
    gdbus: Mutex<Option<std::path::PathBuf>>,
    last: Mutex<Sent>,
    active: std::sync::atomic::AtomicBool,
}

pub const DESKTOP_ID: &str = "vortexmc.desktop";
pub const OBJECT_PATH: &str = "/com/vortexmc/launcher";
pub const MIN_GAP: Duration = Duration::from_millis(500);

impl Default for LinuxTaskbar {
    fn default() -> Self {
        Self {
            gdbus: Mutex::new(None),
            last: Mutex::new((None, None)),
            active: false.into(),
        }
    }
}

/// `str(float)` for the GVariant text, like Python's f-string.
fn pyfloat(f: f64) -> String {
    vx_core::pyjson::float_repr(f)
}

/// The exact gdbus arguments for one update (tested against Python's).
pub fn gdbus_args(gdbus: &str, visible: bool, value: f64) -> Vec<String> {
    let props = format!(
        "{{'progress': <{}>, 'progress-visible': <{}>}}",
        pyfloat(value),
        if visible { "true" } else { "false" }
    );
    vec![
        gdbus.into(),
        "emit".into(),
        "--session".into(),
        "--object-path".into(),
        OBJECT_PATH.into(),
        "--signal".into(),
        "com.canonical.Unity.LauncherEntry.Update".into(),
        format!("application://{DESKTOP_ID}"),
        props,
    ]
}

impl Backend for LinuxTaskbar {
    fn name(&self) -> &'static str {
        "linux"
    }
    fn active(&self) -> bool {
        self.active.load(std::sync::atomic::Ordering::SeqCst)
    }
    fn start(&self) -> bool {
        let found = if cfg!(target_os = "linux") {
            std::env::var_os("PATH").and_then(|p| {
                std::env::split_paths(&p)
                    .map(|d| d.join("gdbus"))
                    .find(|f| f.is_file())
            })
        } else {
            None
        };
        let bus = std::env::var("DBUS_SESSION_BUS_ADDRESS")
            .map(|v| !v.is_empty())
            .unwrap_or(true);
        let on = found.is_some() && bus;
        *self.gdbus.lock().unwrap() = found;
        self.active.store(on, std::sync::atomic::Ordering::SeqCst);
        on
    }
    fn set(&self, state: &str, fraction: f64) {
        if !self.active() {
            return;
        }
        let visible = ["normal", "indeterminate", "paused", "error"].contains(&state);
        let value = if state == "indeterminate" {
            0.0
        } else {
            fraction.clamp(0.0, 1.0)
        };
        let wish = (visible, (value * 100.0).round() as i64);
        {
            let mut last = self.last.lock().unwrap();
            let recent = last.1.is_some_and(|t| t.elapsed() < MIN_GAP);
            if last.0 == Some(wish) || (visible && recent) {
                return;
            }
            *last = (Some(wish), Some(Instant::now()));
        }
        let Some(g) = self.gdbus.lock().unwrap().clone() else {
            return;
        };
        let args = gdbus_args(&g.to_string_lossy(), visible, value);
        let out = std::process::Command::new(&args[0])
            .args(&args[1..])
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status();
        if let Err(e) = out {
            tracing::info!("Launcher progress is not available: {e}");
            self.active
                .store(false, std::sync::atomic::Ordering::SeqCst);
        }
    }
    fn stop(&self) {
        self.set("none", 0.0);
        self.active
            .store(false, std::sync::atomic::Ordering::SeqCst);
    }
}

/// What the window's progress bar is told: (kind, percent 0..=100). Kinds are tao's `ProgressState` names, lower case.
/// Unknown states and "none" clear the bar; the fraction is clamped like taskbar_win.py's `set`.
pub fn window_progress(state: &str, fraction: f64) -> (&'static str, u64) {
    let kind = match state {
        "normal" => "normal",
        "indeterminate" => "indeterminate",
        "error" => "error",
        "paused" => "paused",
        _ => "none",
    };
    let f = if fraction.is_nan() { 0.0 } else { fraction };
    (kind, (f.clamp(0.0, 1.0) * 100.0) as u64)
}

/// Windows taskbar / macOS dock progress through the window (tao's progress bar).
pub struct WindowTaskbar {
    pub ops: Mutex<Option<Arc<dyn crate::window_ctl::WindowOps>>>,
    pub name: &'static str,
}

impl Backend for WindowTaskbar {
    fn name(&self) -> &'static str {
        self.name
    }
    fn active(&self) -> bool {
        self.ops.lock().unwrap().is_some()
    }
    fn start(&self) -> bool {
        self.active()
    }
    fn set(&self, state: &str, fraction: f64) {
        if let Some(o) = self.ops.lock().unwrap().as_ref() {
            o.set_progress(state, fraction)
        }
    }
    fn stop(&self) {
        self.set("none", 0.0);
    }
}

type Title = Arc<dyn Fn(&str) + Send + Sync>;

pub struct Taskbar {
    pub backend: Arc<dyn Backend>,
    title: Mutex<Option<Title>>,
    tasks: Mutex<HashMap<String, Value>>,
    last: Mutex<(String, f64)>,
    flash: std::sync::atomic::AtomicU64,
}

impl Taskbar {
    pub fn new(bus: &EventBus, backend: Arc<dyn Backend>) -> Arc<Self> {
        let me = Arc::new(Self {
            backend,
            title: Mutex::new(None),
            tasks: Mutex::default(),
            last: Mutex::new(("none".into(), 0.0)),
            flash: 0.into(),
        });
        let weak = Arc::downgrade(&me);
        bus.subscribe(
            move |_, d| {
                if let Some(t) = weak.upgrade() {
                    t.on_task(d)
                }
            },
            Some("task"),
        );
        me
    }

    pub fn set_title_hook(&self, f: Title) {
        *self.title.lock().unwrap() = Some(f);
    }

    pub fn start(&self) {
        self.backend.start();
    }

    pub fn stop(&self) {
        self.backend.stop();
    }

    pub fn status(&self) -> Value {
        let last = self.last.lock().unwrap();
        json!({"backend": self.backend.name(), "active": self.backend.active(), "state": last.0, "fraction": last.1})
    }

    /// (state, fraction) for the running tasks.
    pub fn compute(running: &[Value], failed: bool) -> (&'static str, f64) {
        if !running.is_empty() {
            let known: Vec<f64> = running
                .iter()
                .filter_map(|x| x["progress"].as_f64())
                .collect();
            return if known.is_empty() {
                ("indeterminate", 0.0)
            } else {
                ("normal", known.iter().sum::<f64>() / known.len() as f64)
            };
        }
        if failed {
            ("error", 1.0)
        } else {
            ("none", 0.0)
        }
    }

    fn on_task(self: &Arc<Self>, t: &Value) {
        if !t.is_object() {
            return;
        }
        let (state, fraction) = {
            let mut tasks = self.tasks.lock().unwrap();
            let id = t["id"].as_str().unwrap_or("").to_string();
            if vx_core::bridge::truthy(&t["step"]) {
                // A launch task's first event has no step yet. Once one arrives, the task is taken back out.
                if tasks.remove(&id).is_none() {
                    return;
                }
            } else {
                tasks.insert(id, t.clone());
            }
            let running: Vec<Value> = tasks
                .values()
                .filter(|x| x["state"] == "running")
                .cloned()
                .collect();
            let failed = tasks.values().any(|x| x["state"] == "error");
            tasks.retain(|_, x| x["state"] == "running");
            Self::compute(&running, failed && running.is_empty())
        };
        self.apply(state, fraction);
        if state == "error" {
            let gen = self.flash.fetch_add(1, std::sync::atomic::Ordering::SeqCst) + 1;
            let me = self.clone();
            std::thread::spawn(move || {
                std::thread::sleep(ERROR_FLASH);
                if me.flash.load(std::sync::atomic::Ordering::SeqCst) == gen {
                    me.apply("none", 0.0);
                }
            });
        }
    }

    fn apply(&self, state: &str, fraction: f64) {
        *self.last.lock().unwrap() = (state.to_string(), fraction);
        self.backend.set(state, fraction);
        if let Some(f) = self.title.lock().unwrap().as_ref() {
            f(&if state == "normal" {
                format!("{}% · VortexMC", (fraction * 100.0) as i64)
            } else {
                "VortexMC".into()
            });
        }
    }
}
