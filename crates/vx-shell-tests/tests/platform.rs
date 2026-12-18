//! Platform rows (tray_win, taskbar_win, taskbar_mac): the parts that are pure logic and run on every OS. The Win32 and
//! dock calls themselves are only compiled for their target (CI), never run here.

use serde_json::json;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use vx_shell::app::apply_tray;
use vx_shell::taskbar::{window_progress, Backend, WindowTaskbar};
use vx_shell::window_ctl::{
    menu_label, Tray, TrayItems, TrayOpen, TraySelect, WindowController, WindowOps,
};

#[derive(Default)]
struct Rec {
    up: AtomicBool,
    starts: AtomicUsize,
    stops: AtomicUsize,
    can_start: bool,
    items: Mutex<Option<TrayItems>>,
}
impl Tray for Rec {
    fn active(&self) -> bool {
        self.up.load(Ordering::SeqCst)
    }
    fn start(&self, items: TrayItems, _o: TrayOpen, _s: TraySelect) -> bool {
        self.starts.fetch_add(1, Ordering::SeqCst);
        *self.items.lock().unwrap() = Some(items);
        self.up.store(self.can_start, Ordering::SeqCst);
        self.can_start
    }
    fn stop(&self) {
        self.stops.fetch_add(1, Ordering::SeqCst);
        self.up.store(false, Ordering::SeqCst);
    }
}

fn controller(tray: Arc<dyn Tray>) -> Arc<WindowController> {
    WindowController::new(
        &vx_core::events::EventBus::new(),
        Arc::new(|| json!({"tray": true})),
        tray,
        Arc::new(|| Some(json!({"id": "a", "name": "My & Pack"}))),
        Arc::new(|_| Ok(())),
    )
}

#[test]
fn the_tray_follows_the_setting_and_never_starts_twice() {
    let rec = Arc::new(Rec {
        can_start: true,
        ..Default::default()
    });
    let tray: Arc<dyn Tray> = rec.clone();
    let win = controller(tray.clone());
    apply_tray(&tray, &win, true);
    apply_tray(&tray, &win, true); // already up: no second icon
    assert_eq!(rec.starts.load(Ordering::SeqCst), 1);
    assert!(tray.active());
    // the menu the icon asks for is the controller's
    let items = rec.items.lock().unwrap().clone().unwrap()();
    assert_eq!(items[0], ("open".into(), "Open VortexMC".into()));
    assert_eq!(items[1].0, "play:a");
    assert_eq!(items[1].1, "Play My && Pack");
    assert_eq!(items.last().unwrap().0, "quit");
    apply_tray(&tray, &win, false);
    apply_tray(&tray, &win, false); // already gone: no second stop
    assert_eq!(rec.stops.load(Ordering::SeqCst), 1);
    assert!(!tray.active());
}

#[test]
fn a_tray_that_cannot_start_is_retried_on_the_next_change_and_never_raises() {
    let rec = Arc::new(Rec::default()); // start() says no
    let tray: Arc<dyn Tray> = rec.clone();
    let win = controller(tray.clone());
    apply_tray(&tray, &win, true);
    apply_tray(&tray, &win, true);
    assert_eq!(rec.starts.load(Ordering::SeqCst), 2);
    assert!(!tray.active());
    apply_tray(&tray, &win, false); // nothing to stop
    assert_eq!(rec.stops.load(Ordering::SeqCst), 0);
}

#[test]
fn the_null_tray_is_never_active_and_refuses_to_start() {
    let t = vx_shell::window_ctl::NullTray;
    assert!(!t.active());
    assert!(!t.start(Arc::new(Vec::new), Arc::new(|| {}), Arc::new(|_| {})));
    t.stop();
    assert_eq!(vx_shell::tray_win::supported(), cfg!(windows));
}

#[test]
fn menu_labels_are_printable_capped_and_escaped() {
    assert_eq!(menu_label("A&B", 40), "A&&B");
    assert!(!menu_label("a\nb\tc", 40).chars().any(|c| c.is_control()));
    assert!(menu_label(&"x".repeat(100), 40).chars().count() <= 41);
    assert_eq!(menu_label("", 40), "");
}

#[test]
fn window_progress_maps_states_and_clamps() {
    assert_eq!(window_progress("normal", 0.5), ("normal", 50));
    assert_eq!(window_progress("normal", 1.7), ("normal", 100));
    assert_eq!(window_progress("normal", -3.0), ("normal", 0));
    assert_eq!(window_progress("normal", f64::NAN), ("normal", 0));
    assert_eq!(window_progress("indeterminate", 0.0), ("indeterminate", 0));
    assert_eq!(window_progress("error", 1.0), ("error", 100));
    assert_eq!(window_progress("paused", 0.25), ("paused", 25));
    assert_eq!(window_progress("none", 0.9).0, "none");
    assert_eq!(window_progress("bogus", 0.9).0, "none");
}

#[derive(Default)]
struct Win(Mutex<Vec<(String, f64)>>, AtomicBool);
impl WindowOps for Win {
    fn minimize(&self) {}
    fn maximize(&self) {}
    fn restore(&self) {}
    fn hide(&self) {}
    fn show(&self) {}
    fn close(&self) {}
    fn destroy(&self) {
        self.1.store(true, Ordering::SeqCst);
    }
    fn resize(&self, _w: i64, _h: i64) {}
    fn set_title(&self, _t: &str) {}
    fn set_progress(&self, s: &str, f: f64) {
        self.0.lock().unwrap().push((s.into(), f));
    }
}

#[test]
fn the_window_taskbar_is_inactive_until_a_window_is_attached_then_forwards_and_clears_on_stop() {
    for name in ["windows", "mac"] {
        let t = WindowTaskbar {
            ops: Mutex::new(None),
            name,
        };
        assert_eq!(t.name(), name);
        assert!(!t.active() && !t.start());
        t.set("normal", 0.5); // no window yet: dropped, not raised
        let w = Arc::new(Win::default());
        *t.ops.lock().unwrap() = Some(w.clone());
        assert!(t.active() && t.start());
        t.set("normal", 0.5);
        t.stop();
        assert_eq!(
            *w.0.lock().unwrap(),
            [("normal".to_string(), 0.5), ("none".to_string(), 0.0)]
        );
    }
}

#[test]
fn restart_starts_the_new_copy_first_then_quits_after_the_delay_and_a_failed_spawn_keeps_the_window(
) {
    let tray: Arc<dyn Tray> = Arc::new(Rec::default());
    let win = controller(tray);
    let w = Arc::new(Win::default());
    win.attach(w.clone(), false);
    let spawned = AtomicUsize::new(0);
    let r = vx_shell::handlers::restart(
        &win,
        || {
            spawned.fetch_add(1, Ordering::SeqCst);
            Ok(())
        },
        std::time::Duration::from_millis(20),
    );
    assert_eq!(r.unwrap(), json!(true));
    assert_eq!(spawned.load(Ordering::SeqCst), 1);
    let end = std::time::Instant::now() + std::time::Duration::from_secs(5);
    while !w.1.load(Ordering::SeqCst) && std::time::Instant::now() < end {
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    assert!(w.1.load(Ordering::SeqCst), "the window was destroyed");
    let w2 = Arc::new(Win::default());
    win.attach(w2.clone(), false);
    let e = vx_shell::handlers::restart(
        &win,
        || Err(vx_core::VxError::error("no exe")),
        std::time::Duration::from_millis(1),
    )
    .unwrap_err();
    assert_eq!(e.message, "no exe");
    std::thread::sleep(std::time::Duration::from_millis(50));
    assert!(
        !w2.1.load(Ordering::SeqCst),
        "a failed start leaves this launcher open"
    );
}
