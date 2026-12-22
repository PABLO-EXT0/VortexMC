//! Page wiring: builds each page crate's controller and binds it to the Slint globals in
//! `vx-ui-slint/ui/host`. Every closure that crosses threads owns only `Send` data; Slint
//! models and images are built inside `upgrade_in_event_loop`.

mod discover;
mod frame_glue;
mod home;
mod instance;
mod instances;
mod play_flow;
mod settings;
mod start_route;

use slint::ComponentHandle;
use vx_ui_bridge::Bridge;
use vx_ui_slint::{AppWindow, Nav};

pub(crate) use vx_ui_core::{model, route};
pub(crate) use vx_ui_skin::tour;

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

/// The header refresh button: runs every route hook again for the page on screen. Each page's hook reloads its
/// own data on a visit (Home recent, Instances, Discover, Accounts, Horizon, Servers, Skin, Settings), so a
/// refresh reads the same data a fresh visit would. Header panels leave the route alone.
fn refresh_page(ui: &slint::Weak<AppWindow>, routes: &route::RouteDispatch) {
    if let Some(ui) = ui.upgrade() {
        let route = ui.global::<Nav>().get_route();
        routes.dispatch(&route);
    }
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
    vx_ui_build_pill::attach(ui, &bridge, play_flow::play);
    home::attach(ui, &bridge, &mut routes);
    vx_ui_accounts::page::attach(ui, &bridge, &mut routes);
    vx_ui_horizon::page::attach(ui, &bridge, &mut routes);
    instances::attach(ui, &bridge, &mut routes);
    vx_ui_new_instance::attach(ui, &bridge);
    vx_ui_skin_page::attach(ui, &bridge, &mut routes);
    instance::attach(ui, &bridge, &mut routes);
    settings::attach(ui, &mut routes);
    vx_ui_settings_more::page::attach(ui, &bridge, &mut routes);
    let servers_timers = vx_ui_servers_page::attach(ui, &bridge, &mut |hook| routes.add(hook));
    discover_tour(ui, &mut routes);
    discover::attach(ui, &bridge, &mut routes);
    let panel_timer = vx_ui_panels::page::attach(ui, &bridge, &mut routes);
    vx_ui_transfer::attach(ui, &bridge);
    // The saved config decides the first page; the tour always opens Home and never writes the setting.
    let config = bridge.call("get_config", vec![]).ok();
    let startup = config
        .as_ref()
        .filter(|_| !tour::enabled())
        .and_then(start_route::startup_route);
    if !tour::enabled() {
        let saved = config
            .as_ref()
            .map(start_route::saved_route)
            .unwrap_or_default();
        start_route::remember(&bridge, saved, &mut routes);
    }
    // Shared so the header refresh can run the same hooks again for the page on screen.
    let routes = std::rc::Rc::new(routes);
    let refresh_routes = routes.clone();
    let refresh_weak = ui.as_weak();
    ui.global::<Nav>()
        .on_refresh_page(move || refresh_page(&refresh_weak, &refresh_routes));
    ui.global::<Nav>()
        .on_route_changed(move |route| routes.dispatch(&route));
    if let Some(route) = startup {
        ui.global::<Nav>().invoke_go(route.into());
    }
    vx_ui_discover::attach(ui, &bridge, icons);
    vx_ui_settings::attach(ui, &bridge);
    Box::new((frame, panel_timer, servers_timers))
}
