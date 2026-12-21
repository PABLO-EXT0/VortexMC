//! Tour only: PNG capture. A tour entry is saved as one still (`save_tour_shot`), or, with
//! `VORTEXMC_UI_MOTION_FRAMES="0,60,120,200,320"` (ms), as one frame per offset after its route change
//! (`<shot>-t060.png`). Motion stays on in that mode, so the frames show the page transition.

use crate::shot_name;
use slint::ComponentHandle;
use std::path::Path;
use std::time::Duration;
use vx_ui_slint::{AppWindow, Chrome};

/// The latest frame offset allowed: a tour entry's next route change must come after the last frame.
const MAX_FRAME_MS: u64 = 5000;

/// Writes the window's current frame to `path` as a PNG.
pub(crate) fn save_tour_shot_to(window: &AppWindow, path: &Path) {
    // Every mockup shows the bell's unread dot. A panel load that lands after the route change (mockup 38's
    // Settings list, the notifications refresh) can clear it, so the dot is set again right before the snapshot.
    window.global::<Chrome>().set_has_unread(true);
    if let Ok(pixels) = window.window().take_snapshot() {
        if let Ok(file) = std::fs::File::create(path) {
            let mut encoder = png::Encoder::new(file, pixels.width(), pixels.height());
            // A long QA sweep should spend its time in the software renderer, not PNG deflation.
            encoder.set_compression(png::Compression::Fastest);
            encoder.set_color(png::ColorType::Rgba);
            encoder.set_depth(png::BitDepth::Eight);
            if let Ok(mut writer) = encoder.write_header() {
                if writer.write_image_data(pixels.as_bytes()).is_ok() {
                    let _ = writer.finish();
                }
            }
        }
    }
}

/// Writes the window's current frame as the tour shot named for tour entry `name` (see `shot_name`).
pub(crate) fn save_tour_shot(window: &AppWindow, dir: &str, name: &str) {
    let path = Path::new(dir).join(format!("{}.png", shot_name(name)));
    save_tour_shot_to(window, &path);
}

/// Parses `VORTEXMC_UI_MOTION_FRAMES`: comma-separated offsets in ms, sorted and de-duplicated.
pub fn parse_frames(text: &str) -> Result<Vec<u64>, String> {
    let mut frames = Vec::new();
    for part in text.split(',').map(str::trim).filter(|s| !s.is_empty()) {
        let ms: u64 = part.parse().map_err(|_| {
            format!("VORTEXMC_UI_MOTION_FRAMES: '{part}' is not a whole number of ms")
        })?;
        if ms > MAX_FRAME_MS {
            return Err(format!(
                "VORTEXMC_UI_MOTION_FRAMES: {ms} ms is over the {MAX_FRAME_MS} ms limit"
            ));
        }
        frames.push(ms);
    }
    frames.sort_unstable();
    frames.dedup();
    Ok(frames)
}

/// The frame offsets from the environment; None when motion frames are off (unset or empty).
pub fn frames_from_env() -> Result<Option<Vec<u64>>, String> {
    match std::env::var("VORTEXMC_UI_MOTION_FRAMES") {
        Ok(text) => {
            let frames = parse_frames(&text)?;
            Ok((!frames.is_empty()).then_some(frames))
        }
        Err(_) => Ok(None),
    }
}

/// The file name of one frame: `<shot>-t<ms, 3 digits>.png` (`01-home-bookshelf-t060.png`).
pub fn frame_name(shot: &str, ms: u64) -> String {
    format!("{shot}-t{ms:03}.png")
}

/// Schedules one capture per offset, counted from now (the route change that starts the entry).
pub fn schedule(window: slint::Weak<AppWindow>, dir: &str, shot: &str, frames: &[u64]) {
    for &ms in frames {
        let (weak, path) = (window.clone(), Path::new(dir).join(frame_name(shot, ms)));
        slint::Timer::single_shot(Duration::from_millis(ms), move || {
            if let Some(window) = weak.upgrade() {
                save_tour_shot_to(&window, &path);
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::{frame_name, parse_frames};

    #[test]
    fn frames_parse_sorted_and_unique() {
        assert_eq!(
            parse_frames("320, 0,60,120,200,320,60").unwrap(),
            vec![0, 60, 120, 200, 320]
        );
    }

    #[test]
    fn empty_frame_list_is_off() {
        assert_eq!(parse_frames("").unwrap(), Vec::<u64>::new());
        assert_eq!(parse_frames(" , ").unwrap(), Vec::<u64>::new());
    }

    #[test]
    fn bad_frames_are_rejected() {
        assert!(parse_frames("0,fast").is_err());
        assert!(parse_frames("-5").is_err());
        assert!(parse_frames("60000").is_err());
    }

    #[test]
    fn frame_names_pad_the_offset() {
        assert_eq!(
            frame_name("01-home-bookshelf", 60),
            "01-home-bookshelf-t060.png"
        );
        assert_eq!(
            frame_name("servers-two-servers", 0),
            "servers-two-servers-t000.png"
        );
        assert_eq!(frame_name("x", 320), "x-t320.png");
    }
}
