//! Wallpaper decode and the screenshot tour's per-state themes for the window backdrop.
use slint::{ComponentHandle, Image, Rgba8Pixel, SharedPixelBuffer};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use vx_ui_slint::{AppWindow, LogoTint, SettingsState, Tokens};

pub(crate) fn to_image(pixels: vx_ui_skin::wallpaper::Pixels) -> Image {
    let buffer = SharedPixelBuffer::<Rgba8Pixel>::clone_from_slice(
        &pixels.rgba,
        pixels.width,
        pixels.height,
    );
    Image::from_rgba8(buffer)
}

/// Blur radius of the glass backdrop, in logical canvas pixels.
pub(crate) const BLUR_RADIUS: u32 = 18;

/// The wallpaper a window starts with (windmill dusk), used when no custom wallpaper is set.
pub(crate) const DEFAULT_WALLPAPER: &[u8] =
    include_bytes!("../../vx-home/assets/wallpapers/windmill-dusk.webp");

/// Tour only: the wallpaper a mockup state shows. Home 02 and 03 use their own wallpapers; the Discover,
/// Instances, Skin, Accounts, Horizon, Instance and Settings mockups (09-54) use the lakeside cottage. Home 01
/// and the header panels (05-06) keep the default windmill.
pub(crate) fn tour_wallpaper(state: &str) -> &'static [u8] {
    match state {
        "02-home-cherry-dusk" => include_bytes!("../../vx-home/assets/wallpapers/cherry-dusk.webp"),
        "03-home-aurora" | "38-settings-wallpapers" => {
            include_bytes!("../../vx-home/assets/wallpapers/aurora.webp")
        }
        other => {
            // Mockup states are named `NN-...`; 09 to 54 are Discover and everything after it.
            let number: u32 = other
                .split('-')
                .next()
                .and_then(|n| n.parse().ok())
                .unwrap_or(0);
            if (9..=54).contains(&number) {
                include_bytes!("../../vx-home/assets/wallpapers/lakeside.webp")
            } else {
                DEFAULT_WALLPAPER
            }
        }
    }
}

/// Decodes the wallpaper on a worker thread for the window's physical `target` size, then hands the
/// sharp and blurred copies to the UI thread. `generation` must still be the latest one when the
/// decode finishes, otherwise a newer decode has superseded it and its result is dropped.
pub(crate) fn start_wallpaper(
    wallpaper_weak: slint::Weak<AppWindow>,
    custom_wallpaper: Option<std::path::PathBuf>,
    bundled_bytes: &'static [u8],
    target: (u32, u32),
    generation: u64,
    latest: Arc<AtomicU64>,
) {
    std::thread::Builder::new()
        .name("vx-wallpaper".into())
        .spawn(move || {
            // One cache entry per bundled image: the key is the image's address (the bytes are static).
            let key = format!("bundled-{:x}", bundled_bytes.as_ptr() as usize);
            let bundled = || {
                let bytes = bundled_bytes;
                Some((
                    vx_ui_skin::wallpaper::load_blurred_bytes(&key, bytes, target, 0)?,
                    vx_ui_skin::wallpaper::load_blurred_bytes(&key, bytes, target, BLUR_RADIUS)?,
                ))
            };
            // Read the file whole: the bundled ids (and any upload) are read the same way as the built-in bytes.
            let custom = custom_wallpaper.map(|path| {
                let bytes = std::fs::read(&path).ok()?;
                let key = format!("file-{}", path.display());
                Some((
                    vx_ui_skin::wallpaper::load_blurred_bytes(&key, &bytes, target, 0)?,
                    vx_ui_skin::wallpaper::load_blurred_bytes(&key, &bytes, target, BLUR_RADIUS)?,
                ))
            });
            let Some((sharp, blurred)) = custom.flatten().or_else(bundled) else {
                return;
            };
            let accent = vx_ui_skin::wallpaper::accent(&sharp);
            // Images are built on the UI thread; only the raw pixels cross over.
            let _ = wallpaper_weak.upgrade_in_event_loop(move |ui| {
                if latest.load(Ordering::SeqCst) != generation {
                    return;
                }
                ui.set_wallpaper(to_image(sharp));
                ui.set_blurred_wallpaper(to_image(blurred));
                ui.set_wallpaper_ready(true);
                // Stored for the settings side, which may load after this or be switched on later.
                let (r, g, b) = accent;
                let color = slint::Color::from_rgb_u8(r, g, b);
                let settings = ui.global::<SettingsState>();
                settings.set_wallpaper_accent(color);
                settings.set_has_wallpaper_accent(true);
                if settings.get_match_accent() {
                    ui.global::<Tokens>().set_accent(color);
                }
                // The header swirl always follows the wallpaper, whatever the match-accent setting says.
                ui.global::<LogoTint>().set_tint(color);
            });
        })
        .ok();
}

/// The wallpaper file a decode starts from (a copy: the lock is not held across the decode).
pub(crate) fn current_wallpaper_path(
    config: &Mutex<Option<std::path::PathBuf>>,
) -> Option<std::path::PathBuf> {
    config.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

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
    let blurred = vx_ui_skin::wallpaper::load_blurred_bytes(key, bytes, target, BLUR_RADIUS);
    let (Some(sharp), Some(blurred)) = (sharp, blurred) else {
        return;
    };
    // Mockups 02 and 03 show the accent the wallpaper gives in the design: pink and teal.
    let mockup = match key {
        "cherry-dusk" => Some((0xFF, 0xAC, 0xD6)),
        "aurora" => Some((0x79, 0xE5, 0xDC)),
        _ => None,
    };
    let (r, g, b) = mockup.unwrap_or_else(|| vx_ui_skin::wallpaper::accent(&sharp));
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
