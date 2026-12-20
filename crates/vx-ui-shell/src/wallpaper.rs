//! Wallpaper images for the window: the bundled pictures, the screenshot tour's per-state picks, and the
//! background decode that fills the sharp and blurred copies.
use crate::blur;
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

/// The decoded picture is at least this big (physical px, aspect kept): the largest common monitor. A window
/// that fits inside it is drawn from the same picture at any size, so resizing never needs a re-decode.
const DECODE_FLOOR: (u32, u32) = (2560, 1440);

/// The size a wallpaper is decoded at for a window of `width` x `height` physical px: the window scaled up
/// until it covers `DECODE_FLOOR`, then capped as `capped_target` caps it.
pub(crate) fn decode_target(width: u32, height: u32) -> (u32, u32) {
    let (w, h) = (width.max(1) as f64, height.max(1) as f64);
    let k = (DECODE_FLOOR.0 as f64 / w)
        .max(DECODE_FLOOR.1 as f64 / h)
        .max(1.0);
    vx_ui_skin::wallpaper::capped_target((w * k).round() as u32, (h * k).round() as u32)
}

/// True when a picture decoded at `decoded` px covers a window of `window` px in both directions.
pub(crate) fn covers(decoded: (u32, u32), window: (u32, u32)) -> bool {
    decoded.0 >= window.0 && decoded.1 >= window.1
}

/// Sharp and blurred copies of one picture at `target`. `None` when the bytes do not decode.
fn decode_pair(
    key: &str,
    bytes: &[u8],
    target: (u32, u32),
) -> Option<(vx_ui_skin::wallpaper::Pixels, vx_ui_skin::wallpaper::Pixels)> {
    Some((
        vx_ui_skin::wallpaper::load_blurred_bytes(key, bytes, target, 0)?,
        vx_ui_skin::wallpaper::load_blurred_bytes(key, bytes, target, blur::radius())?,
    ))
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
            // Read the file whole: the bundled ids (and any upload) are read the same way as the built-in bytes.
            // The key names the picture for the UI: a new key crossfades, the same key swaps in place.
            let custom = custom_wallpaper.and_then(|path| {
                let bytes = std::fs::read(&path).ok()?;
                let key = format!("file-{}", path.display());
                let (sharp, blurred) = decode_pair(&key, &bytes, target)?;
                Some((key, sharp, blurred))
            });
            // One cache entry per bundled image: the key is the image's address (the bytes are static).
            let picked = custom.or_else(|| {
                let key = format!("bundled-{:x}", bundled_bytes.as_ptr() as usize);
                let (sharp, blurred) = decode_pair(&key, bundled_bytes, target)?;
                Some((key, sharp, blurred))
            });
            let Some((key, sharp, blurred)) = picked else {
                return;
            };
            let accent = vx_ui_skin::wallpaper::accent(&sharp);
            // Images are built on the UI thread; only the raw pixels cross over.
            let _ = wallpaper_weak.upgrade_in_event_loop(move |ui| {
                if latest.load(Ordering::SeqCst) != generation {
                    return;
                }
                ui.set_wallpaper_key(key.into());
                ui.set_wallpaper(to_image(sharp));
                ui.set_blurred_wallpaper(to_image(blurred));
                ui.set_wallpaper_ready(true);
                // Stored for the settings side, which may load after this or be switched on later.
                let (r, g, b) = accent;
                // The app accent and settings swatch get the readable form; the header swirl keeps the raw pick.
                let (ar, ag, ab) = crate::accent::readable_accent(accent);
                let color = slint::Color::from_rgb_u8(ar, ag, ab);
                let settings = ui.global::<SettingsState>();
                settings.set_wallpaper_accent(color);
                settings.set_has_wallpaper_accent(true);
                if settings.get_match_accent() {
                    ui.global::<Tokens>().set_accent(color);
                }
                // The header swirl always follows the wallpaper, whatever the match-accent setting says.
                ui.global::<LogoTint>()
                    .set_tint(slint::Color::from_rgb_u8(r, g, b));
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

#[cfg(test)]
mod tests {
    use super::{covers, decode_target};

    #[test]
    fn small_windows_decode_at_the_monitor_floor() {
        assert_eq!(decode_target(1920, 1080), (2560, 1440));
        assert_eq!(decode_target(1280, 720), (2560, 1440));
        assert_eq!(decode_target(2560, 1440), (2560, 1440));
    }

    #[test]
    fn large_windows_are_capped_and_keep_their_aspect() {
        assert_eq!(decode_target(3840, 2160), (3840, 2160));
        assert_eq!(decode_target(7680, 4320), (3840, 2160));
    }

    #[test]
    fn a_window_inside_the_decoded_picture_needs_no_decode() {
        let decoded = decode_target(1920, 1080);
        assert!(covers(decoded, (1920, 1080)));
        assert!(covers(decoded, (1000, 1400)));
        assert!(!covers(decoded, (2800, 1000)));
    }
}
