//! Wallpapers for the window: the bundled pictures, the screenshot tour's per-state picks, and the background work that
//! turns a picture into the world behind the pages and the colours of the window.
use crate::blur;
use slint::ComponentHandle;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use vx_ui_slint::{AppWindow, LogoTint, SettingsState, Tokens, World};
use vx_ui_world::{Rgba, Scenery};

const WINDMILL: &[u8] = include_bytes!("../../vx-home/assets/wallpapers/windmill-dusk.webp");
const LAKESIDE: &[u8] = include_bytes!("../../vx-home/assets/wallpapers/lakeside.webp");
const AURORA: &[u8] = include_bytes!("../../vx-home/assets/wallpapers/aurora.webp");
const COVE: &[u8] = include_bytes!("../../vx-home/assets/wallpapers/tropical-cove.webp");

const BUNDLED: [(&str, &[u8]); 4] = [
    ("windmill-dusk", WINDMILL),
    ("lakeside", LAKESIDE),
    ("aurora", AURORA),
    ("tropical-cove", COVE),
];

/// A bundled wallpaper by its id, `None` for any other name.
pub(crate) fn bundled(id: &str) -> Option<&'static [u8]> {
    BUNDLED
        .iter()
        .find(|(name, _)| *name == id)
        .map(|(_, bytes)| *bytes)
}

/// The bundled id equal to `id`, or the default one.
pub(crate) fn known(id: &str) -> &'static str {
    BUNDLED
        .iter()
        .find(|(name, _)| *name == id)
        .map_or(DEFAULT_WALLPAPER, |(name, _)| *name)
}

/// The wallpaper a window starts with (windmill dusk), used when no custom wallpaper is set.
pub(crate) const DEFAULT_WALLPAPER: &str = "windmill-dusk";

/// Tour only: the wallpaper a mockup state shows. Home 02 and 03 use their own wallpapers; the Discover,
/// Instances, Skin, Accounts, Horizon, Instance and Settings states (09-54) use the lakeside cottage. Home 01
/// and the header panels (05-06) keep the default windmill.
pub(crate) fn tour_wallpaper(state: &str) -> &'static str {
    match state {
        "02-home-lakeside" => "lakeside",
        "03-home-aurora" | "38-settings-wallpapers" => "aurora",
        other => {
            // Mockup states are named `NN-...`; 09 to 54 are Discover and everything after it.
            let number: u32 = other
                .split('-')
                .next()
                .and_then(|n| n.parse().ok())
                .unwrap_or(0);
            if (9..=54).contains(&number) {
                "lakeside"
            } else {
                DEFAULT_WALLPAPER
            }
        }
    }
}

/// The size a wallpaper is painted at for a window's exact physical pixel dimensions.
pub(crate) fn decode_target(width: u32, height: u32) -> (u32, u32) {
    vx_ui_skin::wallpaper::capped_target(width, height)
}

/// True when a picture decoded at `decoded` px covers a window of `window` px in both directions.
#[cfg(test)]
pub(crate) fn covers(decoded: (u32, u32), window: (u32, u32)) -> bool {
    decoded.0 >= window.0 && decoded.1 >= window.1
}

/// The world and colours for one picture at `target`. `None` when the bytes do not decode. Slow: use a worker.
pub(crate) fn paint(key: &str, bytes: &[u8], target: (u32, u32)) -> Option<Scenery> {
    let rgba = |p: vx_ui_skin::wallpaper::Pixels| Rgba {
        data: p.rgba,
        width: p.width,
        height: p.height,
    };
    // The blurred sky is half size: its columns are repeated to the window width, its rows are not.
    let half = ((target.0 / 2).max(1), (target.1 / 2).max(1));
    let blurred =
        vx_ui_skin::wallpaper::load_blurred_bytes(key, bytes, half, (blur::radius() / 2).max(1))?;
    let sharp = vx_ui_skin::wallpaper::load_blurred_bytes(key, bytes, target, 0)?;
    vx_ui_skin::wallpaper::forget();
    Some(vx_ui_world::paint(
        key,
        &rgba(sharp),
        &rgba(blurred),
        target,
    ))
}

/// Shows a painted world. The accent follows the wallpaper unless the user picked their own in Settings.
pub(crate) fn show(ui: &AppWindow, scenery: Scenery) {
    let accent = scenery.palette.accent;
    vx_ui_world::show(ui, scenery);
    show_accent(ui, accent);
}

/// The colours of a bundled wallpaper are known before it is painted: the window opens in them.
pub(crate) fn show_colors_early(ui: &AppWindow, path: Option<&std::path::Path>) {
    let key = path.map_or(DEFAULT_WALLPAPER.into(), std::path::Path::to_string_lossy);
    if let Some(palette) = vx_ui_world::known_palette(&key) {
        vx_ui_world::recolor(ui, &palette);
        show_accent(ui, palette.accent);
    }
}

fn show_accent(ui: &AppWindow, accent: u32) {
    let accent = vx_ui_world::color(accent);
    // Stored for the settings side, which may load after this or be switched on later.
    let settings = ui.global::<SettingsState>();
    settings.set_wallpaper_accent(accent);
    settings.set_has_wallpaper_accent(true);
    if settings.get_match_accent() {
        ui.global::<Tokens>().set_accent(accent);
    }
    ui.global::<LogoTint>().set_tint(accent);
}

/// Paints the wallpaper on a worker thread for the window's physical `target` size, then hands the result to the UI
/// thread. `generation` must still be the latest one when that finishes, otherwise a newer request has superseded it.
pub(crate) fn start_wallpaper(
    wallpaper_weak: slint::Weak<AppWindow>,
    custom_wallpaper: Option<std::path::PathBuf>,
    fallback: &'static str,
    target: (u32, u32),
    generation: u64,
    latest: Arc<AtomicU64>,
) {
    std::thread::Builder::new()
        .name("vx-wallpaper".into())
        .spawn(move || {
            let custom = custom_wallpaper.and_then(|path| {
                let bytes = std::fs::read(&path).ok()?;
                paint(&path.to_string_lossy(), &bytes, target)
            });
            let Some(scenery) = custom.or_else(|| paint(fallback, bundled(fallback)?, target))
            else {
                return;
            };
            let _ = wallpaper_weak.upgrade_in_event_loop(move |ui| {
                if latest.load(Ordering::SeqCst) == generation {
                    swap(&ui, scenery);
                }
            });
        })
        .ok();
}

/// A new picture fades in through the haze: the old world goes under it first.
fn swap(ui: &AppWindow, scenery: Scenery) {
    let world = ui.global::<World>();
    let same = world.get_wallpaper_name() == scenery.name.as_str();
    if !world.get_ready() || same {
        return show(ui, scenery);
    }
    world.set_ready(false);
    let weak = ui.as_weak();
    slint::Timer::single_shot(std::time::Duration::from_millis(420), move || {
        if let Some(ui) = weak.upgrade() {
            show(&ui, scenery);
        }
    });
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
    fn windows_decode_at_their_physical_size() {
        assert_eq!(decode_target(1920, 1080), (1920, 1080));
        assert_eq!(decode_target(1280, 720), (1280, 720));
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
        assert!(covers(decoded, (1000, 1000)));
        assert!(!covers(decoded, (2800, 1000)));
    }
}
