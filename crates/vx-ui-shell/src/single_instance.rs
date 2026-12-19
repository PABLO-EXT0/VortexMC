//! Second launch: a copy that asks for the window brings the running one to the front.

use slint::winit_030::WinitWindowAccessor;
use slint::ComponentHandle;
use std::net::TcpListener;
use std::sync::atomic::AtomicBool;
use std::sync::Arc;
use vx_ui_slint::AppWindow;

/// Shows the window and brings it up from the taskbar (a second launch asked for it, or the tray and the game
/// returning it). The window keeps its maximized state: only the minimized flag is cleared.
pub(crate) fn bring_to_front(window: AppWindow) {
    let _ = window.window().show();
    let _ = window.window().with_winit_window(|w| {
        w.set_minimized(false);
        w.focus_window();
    });
}

/// Serves second-launch requests on a thread. Each valid request brings the window to the front, unless
/// `leaving` is set (the answer is then "leaving" and nothing runs).
pub fn serve(listener: TcpListener, leaving: Arc<AtomicBool>, weak: slint::Weak<AppWindow>) {
    vx_ui_core::single::serve(listener, leaving, move |_link| {
        vx_ui_core::upgrade_in_event_loop(weak.clone(), bring_to_front);
    });
}
