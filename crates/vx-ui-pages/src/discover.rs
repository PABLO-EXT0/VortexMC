//! Discover route hook: reloads the instance picker, Horizon list and categories on every visit.
//! The screenshot tour keeps its fixtures, so it never calls the bridge here.
use super::route::RouteDispatch;
use super::tour;
use slint::ComponentHandle;
use vx_ui_bridge::Bridge;
use vx_ui_slint::AppWindow;

pub fn attach(ui: &AppWindow, bridge: &Bridge, routes: &mut RouteDispatch) {
    let (w, b) = (ui.as_weak(), bridge.clone());
    routes.add(move |route| {
        if route != vx_ui_discover::ROUTE_ID || tour::enabled() {
            return;
        }
        if let Some(ui) = w.upgrade() {
            vx_ui_discover::controller::load(&ui, &b);
        }
    });
}
