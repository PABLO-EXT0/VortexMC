//! Page wiring: builds each page crate's controller and binds it to the Slint globals in
//! `vx-ui-slint/ui/host`. Every closure that crosses threads owns only `Send` data; Slint
//! models and images are built inside `upgrade_in_event_loop`.

mod accounts;
mod discover;
mod frame_glue;
mod home;
mod horizon;
mod instance;
mod instances;
mod panels;
mod play_flow;
mod route;
mod settings;
mod settings_more;
mod skin;
mod tour;

use slint::{ComponentHandle, ModelRc, VecModel};
use vx_ui_bridge::Bridge;
use vx_ui_slint::{AppWindow, Nav};

pub(crate) fn model<T: Clone + 'static>(rows: Vec<T>) -> ModelRc<T> {
    ModelRc::new(VecModel::from(rows))
}

/// Screenshot tour only: a named Discover state stands in for the live search.
fn discover_tour(ui: &AppWindow, routes: &mut route::RouteDispatch) {
    let w = ui.as_weak();
    routes.add(move |route| {
        if route != "discover" {
            return;
        }
        if let Some(ui) = w.upgrade() {
            if let Some(state) = tour::state_for(&ui, route) {
                vx_ui_discover::controller::tour(&ui, &state);
            }
        }
    });
}

/// Runs on the UI thread before the window shows. The returned guard keeps timers alive.
pub fn attach(
    ui: &AppWindow,
    bridge: Bridge,
    icons: Option<vx_ui_discover::controller::IconFn>,
) -> Box<dyn std::any::Any> {
    let frame = frame_glue::attach(ui);
    if tour::enabled() {
        tour::sign_in_pablo(ui);
    }
    // Slint keeps one handler per callback, so every page adds its hook here and the shell
    // registers the single `Nav.route-changed` handler below.
    let mut routes = route::RouteDispatch::default();
    play_flow::attach(ui, &bridge);
    home::attach(ui, &bridge, &mut routes);
    accounts::attach(ui, &bridge, &mut routes);
    horizon::attach(ui, &bridge, &mut routes);
    instances::attach(ui, &bridge, &mut routes);
    skin::attach(ui, &bridge, &mut routes);
    instance::attach(ui, &bridge, &mut routes);
    settings::attach(ui, &mut routes);
    settings_more::attach(ui, &bridge, &mut routes);
    let servers_timers = vx_ui_servers_page::attach(ui, &bridge, &mut |hook| routes.add(hook));
    discover_tour(ui, &mut routes);
    discover::attach(ui, &bridge, &mut routes);
    let panel_timer = panels::attach(ui, &bridge, &mut routes);
    ui.global::<Nav>()
        .on_route_changed(move |route| routes.dispatch(&route));
    vx_ui_discover::attach(ui, &bridge, icons);
    vx_ui_settings::attach(ui, &bridge);
    Box::new((frame, panel_timer, servers_timers))
}
