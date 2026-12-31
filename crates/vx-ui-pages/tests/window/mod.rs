//! The real window, headless, for tests that press and drag it. The event loop proxy can be set once per process,
//! so each test has its own file.
#![allow(dead_code)]
use serde_json::{json, Value};
use slint::platform::software_renderer::{MinimalSoftwareWindow, RepaintBufferType};
use slint::platform::{EventLoopProxy, Platform, PointerEventButton, WindowAdapter, WindowEvent};
use slint::{ComponentHandle, EventLoopError, LogicalPosition, Model, PhysicalSize, PlatformError};
use std::cell::Cell;
use std::collections::VecDeque;
use std::rc::Rc;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use vx_core::events::EventBus;
use vx_ui_bridge::Bridge;
use vx_ui_slint::{AppWindow, HomeState, InstancesState, World};

type Job = Box<dyn FnOnce() + Send>;
/// Every `set_config` patch the window sent.
pub static SAVED: Mutex<Vec<Value>> = Mutex::new(Vec::new());
static QUEUE: Mutex<VecDeque<Job>> = Mutex::new(VecDeque::new());

thread_local! {
    static NOW: Cell<u64> = const { Cell::new(0) };
}

struct Proxy;
impl EventLoopProxy for Proxy {
    fn quit_event_loop(&self) -> Result<(), EventLoopError> {
        Ok(())
    }
    fn invoke_from_event_loop(&self, event: Job) -> Result<(), EventLoopError> {
        QUEUE.lock().unwrap().push_back(event);
        Ok(())
    }
}

struct Headless(Rc<MinimalSoftwareWindow>);
impl Platform for Headless {
    fn create_window_adapter(&self) -> Result<Rc<dyn WindowAdapter>, PlatformError> {
        Ok(self.0.clone())
    }
    fn duration_since_start(&self) -> Duration {
        Duration::from_millis(NOW.get())
    }
    fn new_event_loop_proxy(&self) -> Option<Box<dyn EventLoopProxy>> {
        Some(Box::new(Proxy))
    }
}

pub fn pass(millis: u64) {
    NOW.set(NOW.get() + millis);
    slint::platform::update_timers_and_animations();
    loop {
        let job = QUEUE.lock().unwrap().pop_front();
        let Some(job) = job else { break };
        job();
    }
}

pub fn settle() {
    for _ in 0..8 {
        std::thread::sleep(Duration::from_millis(5));
        pass(2_000);
    }
}

pub fn click(ui: &AppWindow, x: f32, y: f32) {
    let position = LogicalPosition::new(x, y);
    let button = PointerEventButton::Left;
    let window = ui.window();
    window.dispatch_event(WindowEvent::PointerMoved { position });
    window.dispatch_event(WindowEvent::PointerPressed { position, button });
    pass(50);
    window.dispatch_event(WindowEvent::PointerReleased { position, button });
    pass(50);
}

pub fn main_window(names: &[&str]) -> AppWindow {
    let adapter = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
    slint::platform::set_platform(Box::new(Headless(adapter.clone()))).expect("one per thread");
    let ui = AppWindow::new().expect("window");
    ui.show().expect("show");
    adapter.set_size(PhysicalSize::new(1600, 900));
    let rows: Vec<Value> = names
        .iter()
        .enumerate()
        .map(|(i, n)| json!({"id": n, "name": n, "mc_version": "1.21", "last_played": 100 - i as i64}))
        .collect();
    let bridge = Bridge::new(
        Arc::new(move |name: &str, args: Vec<Value>| {
            if name == "set_config" {
                SAVED.lock().unwrap().push(args[0].clone());
            }
            let data = match name {
                "list_instances" => json!({ "instances": rows }),
                "list_accounts" => json!({"active": "", "accounts": []}),
                "get_config" => json!({"ui": {}}),
                _ => json!({}),
            };
            json!({"ok": true, "data": data})
        }),
        Arc::new(EventBus::new()),
        Vec::new(),
    );
    std::mem::forget(vx_ui_pages::attach(&ui, bridge, None));
    for _ in 0..100 {
        settle();
        if ui.global::<HomeState>().get_instances().row_count() == names.len() {
            break;
        }
    }
    ui.global::<World>().invoke_risen();
    settle();
    ui
}

pub fn selected(ui: &AppWindow) -> String {
    ui.global::<HomeState>().get_selected_id().to_string()
}

/// The arrows sit in the bottom right corner of the page, which ends at the window's edge.
pub fn arrows(width: f32, height: f32, count: usize) -> ((f32, f32), (f32, f32)) {
    let dots = count as f32 * 22.0;
    let y = height - 70.0;
    let right = width - 28.0 - 30.5;
    ((right - 61.0 - 24.0 - dots, y), (right, y))
}

/// Presses at `from`, moves to `to` in a few steps and lets go.
pub fn drag(ui: &AppWindow, from: (f32, f32), to: (f32, f32)) {
    let button = PointerEventButton::Left;
    let window = ui.window();
    let at =
        |t: f32| LogicalPosition::new(from.0 + (to.0 - from.0) * t, from.1 + (to.1 - from.1) * t);
    window.dispatch_event(WindowEvent::PointerMoved { position: at(0.0) });
    window.dispatch_event(WindowEvent::PointerPressed {
        position: at(0.0),
        button,
    });
    for step in 1..=10 {
        pass(30);
        let position = at(step as f32 / 10.0);
        window.dispatch_event(WindowEvent::PointerMoved { position });
    }
    pass(400);
    window.dispatch_event(WindowEvent::PointerReleased {
        position: at(1.0),
        button,
    });
    settle();
}

pub fn order(ui: &AppWindow) -> String {
    let rows = ui.global::<HomeState>().get_instances();
    rows.iter().map(|r| r.id.to_string()).collect()
}

pub fn shown(ui: &AppWindow) -> String {
    let rows = ui.global::<InstancesState>().get_instances();
    rows.iter().map(|r| r.id.to_string()).collect()
}

/// The order last saved for the sidebar. Saving runs on a worker.
pub fn saved_order() -> String {
    for _ in 0..200 {
        std::thread::sleep(Duration::from_millis(5));
        let saved = SAVED.lock().unwrap();
        let found = saved
            .iter()
            .rev()
            .find_map(|p| p["ui"]["sidebar_order"].as_array());
        if let Some(order) = found {
            return order.iter().filter_map(Value::as_str).collect();
        }
    }
    String::new()
}
