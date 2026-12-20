//! The Settings tab's instance picture: the preview, and Choose picture / Remove. They make the same bridge calls
//! as the Home card (`pick_instance_cover`, `clear_instance_cover`).
use super::{load_section, open_id};
use crate::Settings;
use serde_json::{json, Value};
use slint::ComponentHandle;
use vx_ui_bridge::Bridge;
use vx_ui_instance::source_image;
use vx_ui_slint::{AppWindow, InstanceMoreState};

const PICK: &str = "pick_instance_cover";
const CLEAR: &str = "clear_instance_cover";

/// Fills the preview from the saved settings. The frame is 96 x 54 px, decoded at 2x for sharp edges.
pub(super) fn apply(ui: &AppWindow, cfg: &Settings) {
    let s = ui.global::<InstanceMoreState>();
    s.set_cover(source_image(&cfg.cover, 192));
    s.set_cover_custom(cfg.cover_custom);
}

/// Runs `pick_instance_cover` or `clear_instance_cover` for the open instance. A cancelled picker answers null and
/// changes nothing. A saved change refreshes the instance page (its header and cover) and this preview.
pub(super) fn change(ui: &AppWindow, bridge: &Bridge, method: &'static str) {
    let id = open_id(ui);
    let (w, b) = (ui.as_weak(), bridge.clone());
    bridge.spawn(method, vec![json!(id)], move |result| {
        vx_ui_core::upgrade_in_event_loop(w, move |ui| match result {
            Ok(Value::Null) if method == PICK => {}
            Ok(_) => {
                ui.global::<InstanceMoreState>().invoke_settings_saved();
                load_section(&ui, &b, "Settings");
            }
            Err(e) => ui
                .global::<InstanceMoreState>()
                .set_save_error(e.message.into()),
        });
    });
}

/// Wires the two picture buttons. Called from `attach`.
pub(super) fn attach(ui: &AppWindow, bridge: &Bridge) {
    let s = ui.global::<InstanceMoreState>();
    let (w, b) = (ui.as_weak(), bridge.clone());
    s.on_pick_cover(move || {
        if let Some(ui) = w.upgrade() {
            change(&ui, &b, PICK);
        }
    });
    let (w, b) = (ui.as_weak(), bridge.clone());
    s.on_reset_cover(move || {
        if let Some(ui) = w.upgrade() {
            change(&ui, &b, CLEAR);
        }
    });
}
