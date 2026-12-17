//! Screenshot tour glue. The tour opens a route as `Route@state`; a page that finds a state for its
//! route shows that state's fixture instead of asking the bridge. The state is set only by the tour
//! timer (VORTEXMC_UI_TOUR), so none of this runs in a normal launch.
use slint::ComponentHandle;
use vx_ui_slint::{AppWindow, Nav};

/// The state the tour opened `route` with, or None on a normal visit.
pub(crate) fn state_for(ui: &AppWindow, route: &str) -> Option<String> {
    let state = ui.get_screenshot_state();
    (!state.is_empty() && ui.global::<Nav>().get_route() == route).then(|| state.to_string())
}
