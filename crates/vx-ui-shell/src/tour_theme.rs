//! Screenshot tour theme: applies the Home wallpaper and accent for a named tour state.

use crate::{blur, to_image, DEFAULT_WALLPAPER};
use slint::ComponentHandle;
use vx_ui_slint::{AppWindow, LogoTint, SettingsState, Tokens};

/// Bundled themes the screenshot tour applies (mockups 02 and 03): the wallpaper and the accent the app decodes from it.
const TOUR_CHERRY_DUSK: &[u8] = include_bytes!("../../vx-home/assets/wallpapers/cherry-dusk.webp");
const TOUR_AURORA: &[u8] = include_bytes!("../../vx-home/assets/wallpapers/aurora.webp");

/// Screenshot tour only: sets the Home wallpaper (sharp and blurred) and accent for a named theme state. Any other
/// state restores the bundled windmill wallpaper and `default_accent`.
pub(crate) fn set_tour_theme(ui: &AppWindow, state: &str, default_accent: slint::Color) {
    let theme = match state {
        "02-home-cherry-dusk" => Some(("cherry-dusk", TOUR_CHERRY_DUSK)),
        "03-home-aurora" => Some(("aurora", TOUR_AURORA)),
        _ => None,
    };
    let (key, bytes) = theme.unwrap_or(("bundled-windmill", DEFAULT_WALLPAPER));
    let size = ui.window().size();
    let target = vx_ui_skin::wallpaper::capped_target(size.width, size.height);
    let sharp = vx_ui_skin::wallpaper::load_blurred_bytes(key, bytes, target, 0);
    let blurred = vx_ui_skin::wallpaper::load_blurred_bytes(key, bytes, target, blur::radius());
    let (Some(sharp), Some(blurred)) = (sharp, blurred) else {
        return;
    };
    // Mockups 02 and 03 show the accent the wallpaper gives in the design: pink and teal.
    let mockup = match key {
        "cherry-dusk" => Some((0xFF, 0xAC, 0xD6)),
        "aurora" => Some((0x79, 0xE5, 0xDC)),
        _ => None,
    };
    let (r, g, b) = mockup
        .unwrap_or_else(|| crate::accent::readable_accent(vx_ui_skin::wallpaper::accent(&sharp)));
    let logo = vx_ui_skin::wallpaper::accent(&sharp);
    let color = if theme.is_some() {
        slint::Color::from_rgb_u8(r, g, b)
    } else {
        default_accent
    };
    ui.set_wallpaper(to_image(sharp));
    ui.set_blurred_wallpaper(to_image(blurred));
    ui.set_wallpaper_ready(true);
    ui.global::<LogoTint>()
        .set_tint(slint::Color::from_rgb_u8(logo.0, logo.1, logo.2));
    let settings = ui.global::<SettingsState>();
    settings.set_wallpaper_accent(slint::Color::from_rgb_u8(r, g, b));
    settings.set_has_wallpaper_accent(true);
    // Match accent is on for the two Home themes only; the default state turns it off again.
    settings.set_match_accent(theme.is_some());
    ui.global::<Tokens>().set_accent(color);
}
