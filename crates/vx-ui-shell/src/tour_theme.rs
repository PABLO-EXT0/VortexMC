//! Screenshot tour theme: applies the Home wallpaper and accent for a named tour state.

use crate::wallpaper;
use slint::ComponentHandle;
use vx_ui_slint::{AppWindow, SettingsState, Tokens};

/// Screenshot tour only: shows the wallpaper of a named theme state with its own accent. Any other state restores the
/// default wallpaper and `default_accent`.
pub(crate) fn set_tour_theme(ui: &AppWindow, state: &str, default_accent: slint::Color) {
    let themed = matches!(state, "02-home-lakeside" | "03-home-aurora");
    let id = wallpaper::tour_wallpaper(if themed { state } else { "" });
    let size = ui.window().size();
    let target = wallpaper::decode_target(size.width, size.height);
    let Some(scenery) =
        wallpaper::bundled(id).and_then(|bytes| wallpaper::paint(id, bytes, target))
    else {
        return;
    };
    // Match accent is on for the two Home themes only; the default state turns it off again.
    ui.global::<SettingsState>().set_match_accent(themed);
    wallpaper::show(ui, scenery);
    if !themed {
        ui.global::<Tokens>().set_accent(default_accent);
    }
}
