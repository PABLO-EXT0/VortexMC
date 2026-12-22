//! Horizon route data and background bridge controller.
pub const ROUTE_ID: &str = "horizon";
pub const ROUTE_TITLE: &str = "Horizon";
mod controller;
pub mod page;
mod server_panel;
mod view_model;

pub use controller::Controller;
pub use view_model::{
    from_bridge_data, BuildRow, DiskRow, HorizonViewModel, InstanceRow, ServerPanel, SetupStep,
};

/// Stable screenshot scenario names consumed by the launcher screenshot harness.
pub fn screenshot_states() -> &'static [&'static str] {
    &[
        "default",
        "empty",
        "loading",
        "error",
        "mockup-windows",
        "mockup-linux",
        "scrolled-bottom",
        "20-builds",
        "two-instances",
        "update-available",
        "server-setup",
        "server-console",
    ]
}

/// Deterministic fixtures; callers must use these only in screenshot mode.
pub fn screenshot_fixture(state: &str) -> Option<HorizonViewModel> {
    view_model::fixture(state)
}
