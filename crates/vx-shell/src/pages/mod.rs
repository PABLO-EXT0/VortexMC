//! Page wiring: builds each page crate's controller and binds it to the Slint globals in
//! `vx-ui-slint/ui/host`. Every closure that crosses threads owns only `Send` data; Slint
//! models and images are built inside `upgrade_in_event_loop`.

mod accounts;
mod frame_glue;
mod home;
mod horizon;
mod instances;
mod panels;
mod skin;

use slint::{ModelRc, VecModel};
use vx_ui_bridge::Bridge;
use vx_ui_slint::AppWindow;

pub(crate) fn model<T: Clone + 'static>(rows: Vec<T>) -> ModelRc<T> {
    ModelRc::new(VecModel::from(rows))
}

/// Runs on the UI thread before the window shows. The returned guard keeps timers alive.
pub fn attach(
    ui: &AppWindow,
    bridge: Bridge,
    icons: Option<vx_ui_discover::controller::IconFn>,
) -> Box<dyn std::any::Any> {
    let frame = frame_glue::attach(ui);
    home::attach(ui, &bridge);
    accounts::attach(ui, &bridge);
    horizon::attach(ui, &bridge);
    instances::attach(ui, &bridge);
    skin::attach(ui, &bridge);
    let panel_timer = panels::attach(ui, &bridge);
    vx_ui_discover::attach(ui, &bridge, icons);
    vx_ui_settings::attach(ui, &bridge);
    Box::new((frame, panel_timer))
}
