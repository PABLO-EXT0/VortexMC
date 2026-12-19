//! Import from other launchers, instance zip import, world copy/move and config reset/restore
//! (owner item 9, BE-HEALTH-03). Binds `TransferState` (ui/host/transfer.slint) to the bridge.
//! Each flow is its own module: `import` (sources, zip, review, install), `world` (copy/move a
//! world to other instances) and `config` (reset and restore an instance's config folder).
mod config;
mod import;
mod tasks;
mod world;

use slint::ComponentHandle;
use vx_ui_bridge::Bridge;
use vx_ui_slint::{AppWindow, TransferState};

/// Connects every TransferState callback. Call once on the UI thread.
pub fn attach(ui: &AppWindow, bridge: &Bridge) {
    import::attach(ui, bridge);
    world::attach(ui, bridge);
    config::attach(ui, bridge);
    let w = ui.as_weak();
    ui.global::<TransferState>().on_close(move || {
        if let Some(ui) = w.upgrade() {
            close(&ui);
        }
    });
}

/// Hides the open dialog and clears its transient state.
pub(crate) fn close(ui: &AppWindow) {
    let s = ui.global::<TransferState>();
    import::forget_review();
    tasks::forget();
    s.set_dialog("".into());
    s.set_step("".into());
    s.set_busy(false);
    s.set_error("".into());
    s.set_status("".into());
    s.set_progress(-1.0);
}
