//! Presses the real window's island buttons on Home: the arrows, the dots and the far islands.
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
use vx_ui_slint::{AppWindow, HomeState, World};

type Job = Box<dyn FnOnce() + Send>;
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

fn pass(millis: u64) {
    NOW.set(NOW.get() + millis);
    slint::platform::update_timers_and_animations();
    loop {
        let job = QUEUE.lock().unwrap().pop_front();
        let Some(job) = job else { break };
        job();
    }
}

fn settle() {
    for _ in 0..8 {
        std::thread::sleep(Duration::from_millis(5));
        pass(2_000);
    }
}

fn click(ui: &AppWindow, x: f32, y: f32) {
    let position = LogicalPosition::new(x, y);
    let button = PointerEventButton::Left;
    let window = ui.window();
    window.dispatch_event(WindowEvent::PointerMoved { position });
    window.dispatch_event(WindowEvent::PointerPressed { position, button });
    pass(50);
    window.dispatch_event(WindowEvent::PointerReleased { position, button });
    pass(50);
}

fn main_window(names: &[&str]) -> AppWindow {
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
        Arc::new(move |name: &str, _: Vec<Value>| {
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

fn selected(ui: &AppWindow) -> String {
    ui.global::<HomeState>().get_selected_id().to_string()
}

fn shot(adapter: &MinimalSoftwareWindow, name: &str) {
    let mut buf = vec![slint::Rgb8Pixel::default(); 1600 * 900];
    adapter.request_redraw();
    adapter.draw_if_needed(|r| {
        r.render(&mut buf, 1600);
    });
    let raw: Vec<u8> = buf.iter().flat_map(|p| [p.r, p.g, p.b]).collect();
    std::fs::write(format!("/tmp/vx/shot_{name}.raw"), raw).unwrap();
}

/// The arrows sit in the bottom right corner of the page, which ends at the window's edge.
fn arrows(width: f32, height: f32, count: usize) -> ((f32, f32), (f32, f32)) {
    let dots = count as f32 * 22.0;
    let y = height - 70.0;
    let right = width - 28.0 - 30.5;
    ((right - 61.0 - 24.0 - dots, y), (right, y))
}

#[test]
fn the_arrows_and_the_far_islands_go_to_other_islands() {
    let ui = main_window(&["a", "b", "c", "d"]);
    let (left, right) = arrows(1600.0, 900.0, 4);
    for (at, want) in [
        (right, "b"),
        (right, "c"),
        (right, "d"),
        (right, "a"),
        (left, "d"),
        (left, "c"),
    ] {
        click(&ui, at.0, at.1);
        settle();
        assert_eq!(selected(&ui), want, "clicked {at:?}");
    }
    // The first far spot holds the island after the selected one, the second the one after that.
    for (x, y, size, want) in [(1308.0, 470.0, 253.0, "d"), (1412.0, 153.0, 165.0, "a")] {
        ui.global::<HomeState>().invoke_select_instance("c".into());
        settle();
        let (wx, wy) = ((1600.0 - 282.0) / 1638.0, 900.0 / 1080.0);
        click(&ui, 282.0 + x * wx + size / 2.0, y * wy + size / 2.0);
        settle();
        assert_eq!(selected(&ui), want);
    }
}
