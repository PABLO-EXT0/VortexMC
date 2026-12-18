use slint::ComponentHandle;
use vx_ui_frame::{self as frame, Edge};
use vx_ui_slint::AppWindow;

/// Frame setup, edge resizing and the maximized state mirror. Returns the timer to keep alive.
pub fn attach(ui: &AppWindow) -> slint::Timer {
    frame::setup(ui.window());
    let weak = ui.as_weak();
    ui.on_resize_edge(move |name| {
        if let (Some(ui), Some(edge)) = (weak.upgrade(), Edge::from_name(name.as_str())) {
            frame::start_resize(ui.window(), edge);
        }
    });
    let weak = ui.as_weak();
    ui.on_drag_window(move || {
        if let Some(ui) = weak.upgrade() {
            frame::start_drag(ui.window());
        }
    });
    let timer = slint::Timer::default();
    let weak = ui.as_weak();
    timer.start(
        slint::TimerMode::Repeated,
        std::time::Duration::from_millis(100),
        move || {
            if let Some(ui) = weak.upgrade() {
                ui.set_window_maximized(frame::sync_state(ui.window()));
            }
        },
    );
    timer
}
