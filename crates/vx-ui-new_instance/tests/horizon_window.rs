//! Presses the real window's buttons to make a Horizon instance. The backend alone could make one all along while
//! the window had no control for it, so these tests start from a click and nothing else.
use serde_json::{json, Value};
use slint::platform::software_renderer::{MinimalSoftwareWindow, RepaintBufferType};
use slint::platform::{Platform, PointerEventButton, WindowAdapter, WindowEvent};
use slint::{ComponentHandle, LogicalPosition, PhysicalSize, PlatformError};
use std::cell::Cell;
use std::rc::Rc;
use std::sync::{mpsc, Arc};
use std::time::Duration;
use vx_core::events::EventBus;
use vx_ui_bridge::Bridge;
use vx_ui_slint::{AppWindow, HorizonBuild, HorizonState, Nav, NewInstanceState};

const WIDTH: u32 = 1600;
const HEIGHT: u32 = 900;

thread_local! {
    static NOW: Cell<u64> = const { Cell::new(0) };
}

struct Headless(Rc<MinimalSoftwareWindow>);

impl Platform for Headless {
    fn create_window_adapter(&self) -> Result<Rc<dyn WindowAdapter>, PlatformError> {
        Ok(self.0.clone())
    }
    fn duration_since_start(&self) -> Duration {
        Duration::from_millis(NOW.get())
    }
}

fn window() -> AppWindow {
    let adapter = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
    slint::platform::set_platform(Box::new(Headless(adapter.clone()))).expect("one per thread");
    let ui = AppWindow::new().expect("window");
    ui.show().expect("show");
    adapter.set_size(PhysicalSize::new(WIDTH, HEIGHT));
    ui
}

/// Lets animations finish, so things are where a player would click them.
fn settle() {
    for _ in 0..4 {
        NOW.set(NOW.get() + 2_000);
        slint::platform::update_timers_and_animations();
    }
}

/// Clicks across the window, row by row, until `done` says the click that was wanted has happened. `reset` puts the
/// screen back after a click that did something else.
fn click_until(ui: &AppWindow, reset: impl Fn(), done: impl Fn() -> bool) -> bool {
    let button = PointerEventButton::Left;
    reset();
    settle();
    for y in (8..HEIGHT).step_by(16) {
        for x in (8..WIDTH).step_by(24) {
            let position = LogicalPosition::new(x as f32, y as f32);
            let window = ui.window();
            window.dispatch_event(WindowEvent::PointerMoved { position });
            window.dispatch_event(WindowEvent::PointerPressed { position, button });
            window.dispatch_event(WindowEvent::PointerReleased { position, button });
            if done() {
                return true;
            }
            reset();
        }
    }
    false
}

#[test]
fn the_new_instance_dialog_makes_a_horizon_instance() {
    let ui = window();
    let (sent, received) = mpsc::channel::<(String, Vec<Value>)>();
    let bridge = Bridge::new(
        Arc::new(move |name: &str, args: Vec<Value>| {
            let _ = sent.send((name.to_string(), args));
            json!({"ok": true, "data": {}})
        }),
        Arc::new(EventBus::new()),
        Vec::new(),
    );
    vx_ui_new_instance::attach(&ui, &bridge);
    let state = ui.global::<NewInstanceState>();
    state.invoke_show(0, "".into());

    let picked = click_until(
        &ui,
        || {
            if !state.get_open() || state.get_mode() != 0 {
                state.invoke_show(0, "".into());
            }
        },
        || state.get_horizon(),
    );
    assert!(
        picked,
        "no button in the New instance dialog chooses Horizon"
    );

    let native = click_until(
        &ui,
        || {
            if !state.get_open() || !state.get_horizon() {
                state.invoke_show_horizon();
            }
        },
        || state.get_horizon_native(),
    );
    assert!(
        native,
        "no button in the New instance dialog chooses Native"
    );

    // No Minecraft version is chosen (none was ever listed): Horizon brings its own, so Create must work.
    let created = click_until(
        &ui,
        || {
            if !state.get_open() || !state.get_horizon() {
                state.invoke_show_horizon();
                state.set_horizon_native(true);
            }
        },
        || state.get_busy(),
    );
    assert!(created, "Create cannot be pressed for a Horizon instance");
    let spec = loop {
        let (name, args) = received
            .recv_timeout(Duration::from_secs(10))
            .expect("create_instance was not called");
        if name == "create_instance" {
            break args;
        }
    };
    assert_eq!(
        spec,
        vec![json!({"type": "horizon", "name": "", "channel": "native"})]
    );
}

#[test]
fn the_horizon_page_offers_a_new_instance_when_there_is_none() {
    let ui = window();
    // Signed in, tools and a base build installed, no Horizon instance yet.
    let page = ui.global::<HorizonState>();
    page.set_loading(false);
    page.set_player_done(true);
    page.set_tools_done(true);
    page.set_builds(vx_ui_core::model(vec![HorizonBuild::default()]));
    let dialog = ui.global::<NewInstanceState>();
    let nav = ui.global::<Nav>();

    // The sidebar has a plain "New instance" too, so only a dialog with Horizon already chosen counts.
    let opened = click_until(
        &ui,
        || {
            if dialog.get_open() {
                dialog.set_loader_index(0);
                dialog.set_open(false);
                settle();
            }
            if nav.get_route() != "horizon" {
                nav.invoke_go("horizon".into());
                settle();
            }
        },
        || dialog.get_open() && dialog.get_horizon(),
    );
    assert!(
        opened,
        "nothing on the Horizon page opens New instance with Horizon chosen"
    );
}
