//! Window size and position (services/window_state.py): saved debounced as the window changes; maximized and
//! minimized states never overwrite the normal size.

use serde_json::{json, Map, Value};
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::time::Duration;

pub const SAVE_DELAY: Duration = Duration::from_millis(600);

struct Inner {
    pending: Map<String, Value>,
    maximized: bool,
    minimized: bool,
}

/// Where the patch goes (the config store in the app, a fake in tests).
pub type Save = Arc<dyn Fn(&Value) + Send + Sync>;

#[derive(Clone)]
pub struct WindowState {
    inner: Arc<Mutex<Inner>>,
    save: Save,
    /// One message per change; wakes the debounce worker.
    kick: Sender<()>,
}

impl WindowState {
    pub fn new(saved_maximized: bool, save: Save, delay: Duration) -> Self {
        let inner = Arc::new(Mutex::new(Inner {
            pending: Map::new(),
            maximized: saved_maximized,
            minimized: false,
        }));
        let (kick, wake) = channel();
        let (worker_inner, worker_save) = (inner.clone(), save.clone());
        // One worker per window state, however many changes come in (a drag-resize sends hundreds).
        std::thread::Builder::new()
            .name("vx-window-state".into())
            .spawn(move || debounce(wake, worker_inner, worker_save, delay))
            .ok();
        Self { inner, save, kick }
    }

    fn change(&self, patch: Map<String, Value>) {
        self.inner.lock().unwrap().pending.extend(patch);
        let _ = self.kick.send(());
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
        take_and_save(&self.inner, &self.save);
    }
}

/// Saves whatever is pending, if anything is.
fn take_and_save(inner: &Mutex<Inner>, save: &Save) {
    let patch = std::mem::take(&mut inner.lock().unwrap().pending);
    if !patch.is_empty() {
        save(&json!({"window": patch}));
    }
}

/// The single debounce worker: after a change, waits until `delay` passes with no further change, then saves.
/// Ends (after a last save) once every `WindowState` clone is gone.
fn debounce(wake: Receiver<()>, inner: Arc<Mutex<Inner>>, save: Save, delay: Duration) {
    'changes: while wake.recv().is_ok() {
        loop {
            match wake.recv_timeout(delay) {
                Ok(()) => {}
                Err(RecvTimeoutError::Timeout) => break,
                Err(RecvTimeoutError::Disconnected) => break 'changes,
            }
        }
        take_and_save(&inner, &save);
    }
    take_and_save(&inner, &save);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_burst_of_changes_is_saved_once() {
        let saves = Arc::new(Mutex::new(Vec::<Value>::new()));
        let sink = saves.clone();
        let st = WindowState::new(
            false,
            Arc::new(move |patch: &Value| sink.lock().unwrap().push(patch.clone())),
            Duration::from_millis(100),
        );
        for step in 0..200 {
            st.resized(1000.0 + f64::from(step), 700.0);
        }
        std::thread::sleep(Duration::from_millis(500));
        let saves = saves.lock().unwrap();
        assert_eq!(saves.len(), 1, "one save for the settled size");
        assert_eq!(saves[0]["window"]["width"], 1199);
    }
}
