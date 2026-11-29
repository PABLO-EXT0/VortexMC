//! Window size and position (services/window_state.py): saved debounced as the window changes; maximized and
//! minimized states never overwrite the normal size.

use serde_json::{json, Map, Value};
use std::sync::{Arc, Mutex};
use std::time::Duration;

pub const SAVE_DELAY: Duration = Duration::from_millis(600);

struct Inner {
    pending: Map<String, Value>,
    generation: u64,
    maximized: bool,
    minimized: bool,
}

/// Where the patch goes (the config store in the app, a fake in tests).
pub type Save = Arc<dyn Fn(&Value) + Send + Sync>;

#[derive(Clone)]
pub struct WindowState {
    inner: Arc<Mutex<Inner>>,
    save: Save,
    delay: Duration,
}

impl WindowState {
    pub fn new(saved_maximized: bool, save: Save, delay: Duration) -> Self {
        Self {
            inner: Arc::new(Mutex::new(Inner {
                pending: Map::new(),
                generation: 0,
                maximized: saved_maximized,
                minimized: false,
            })),
            save,
            delay,
        }
    }

    fn change(&self, patch: Map<String, Value>) {
        let gen = {
            let mut i = self.inner.lock().unwrap();
            i.pending.extend(patch);
            i.generation += 1;
            i.generation
        };
        let me = self.clone();
        std::thread::spawn(move || {
            std::thread::sleep(me.delay);
            if me.inner.lock().unwrap().generation == gen {
                me.flush();
            }
        });
    }

    pub fn resized(&self, width: f64, height: f64) {
        let skip = {
            let i = self.inner.lock().unwrap();
            i.maximized || i.minimized
        };
        if !skip {
            let w = (width as i64).clamp(900, 10000);
            let h = (height as i64).clamp(600, 10000);
            self.change(
                json!({"width": w, "height": h})
                    .as_object()
                    .unwrap()
                    .clone(),
            );
        }
    }

    pub fn moved(&self, x: f64, y: f64) {
        let skip = {
            let i = self.inner.lock().unwrap();
            i.maximized || i.minimized
        };
        if !skip && (-20000.0..=20000.0).contains(&x) && (-20000.0..=20000.0).contains(&y) {
            self.change(
                json!({"x": x as i64, "y": y as i64})
                    .as_object()
                    .unwrap()
                    .clone(),
            );
        }
    }

    pub fn maximized(&self) {
        self.inner.lock().unwrap().maximized = true;
        self.change(json!({"maximized": true}).as_object().unwrap().clone());
    }

    pub fn minimized(&self) {
        self.inner.lock().unwrap().minimized = true;
    }

    pub fn restored(&self) {
        let was_min = {
            let mut i = self.inner.lock().unwrap();
            let m = i.minimized;
            if m {
                i.minimized = false;
            } else {
                i.maximized = false;
            }
            m
        };
        if !was_min {
            self.change(json!({"maximized": false}).as_object().unwrap().clone());
        }
    }

    pub fn is_maximized(&self) -> bool {
        self.inner.lock().unwrap().maximized
    }

    pub fn is_minimized(&self) -> bool {
        self.inner.lock().unwrap().minimized
    }

    /// Save what is pending now (also called when the window closes).
    pub fn flush(&self) {
        let patch = {
            let mut i = self.inner.lock().unwrap();
            i.generation += 1;
            std::mem::take(&mut i.pending)
        };
        if !patch.is_empty() {
            (self.save)(&json!({"window": patch}));
        }
    }
}
