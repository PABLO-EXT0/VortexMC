//! Bounded wallpaper decoding and cached backdrop blur. Call from a worker thread.
use image::imageops::FilterType;
use image::{DynamicImage, RgbaImage};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

#[derive(Clone)]
pub struct Pixels {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

/// Pick a vivid, legible accent from the most saturated mid-tone wallpaper pixels.
pub fn accent(pixels: &Pixels) -> (u8, u8, u8) {
    let mut best = (0u16, (255u8, 210u8, 119u8));
    for px in pixels.rgba.as_chunks::<4>().0.iter().step_by(32) {
        let (r, g, b) = (px[0], px[1], px[2]);
        let hi = r.max(g).max(b);
        let lo = r.min(g).min(b);
        if !(52..=238).contains(&hi) {
            continue;
        }
        let score = (hi - lo) as u16;
        if score > best.0 {
            best = (score, (r, g, b));
        }
    }
    best.1
}
/// Largest sharp copy kept in RAM. 2560x1440 RGBA is about 14.7 MB.
pub const MAX_TARGET: (u32, u32) = (2560, 1440);
/// Blurred copies are stored at 1/BLUR_DIVISOR of the sharp size: blur hides the detail anyway.
const BLUR_DIVISOR: u32 = 4;

/// Cache key: the caller's stable key, the target width and height, and the blur radius.
type CacheKey = (PathBuf, u32, u32, u32);
static CACHE: OnceLock<Mutex<HashMap<CacheKey, Pixels>>> = OnceLock::new();

/// Physical window size, scaled down to fit `MAX_TARGET` while keeping the aspect ratio.
pub fn capped_target(width: u32, height: u32) -> (u32, u32) {
    let (w, h) = (width.max(1) as f64, height.max(1) as f64);
    let k = (MAX_TARGET.0 as f64 / w)
        .min(MAX_TARGET.1 as f64 / h)
        .min(1.0);
    (
        ((w * k).round() as u32).max(1),
        ((h * k).round() as u32).max(1),
    )
}

/// Cover-fits `image` to exactly `width` x `height` (aspect kept, centre crop). Smaller sources are
/// upscaled with the same filter: Slint's software renderer scales images with nearest-neighbour,
/// so the copy must already be at its drawn pixel size to stay smooth.
fn cover(image: &DynamicImage, width: u32, height: u32, filter: FilterType) -> RgbaImage {
    image.resize_to_fill(width, height, filter).to_rgba8()
}

/// Decode a wallpaper path and pre-blur it for glass panels. Call from a worker thread.
/// `target` is the window's physical size (see `capped_target`); `radius` 0 gives the sharp copy.
pub fn load_blurred(path: &Path, target: (u32, u32), radius: u32) -> Option<Pixels> {
    let metadata = std::fs::metadata(path).ok()?;
    if !metadata.is_file() || metadata.len() > 64 * 1024 * 1024 {
        return None;
    }
    let bytes = std::fs::read(path).ok()?;
    load_blurred_bytes(&path.to_string_lossy(), &bytes, target, radius)
}

/// Decode bundled or downloaded image bytes and cache the result by caller supplied stable key,
/// target size and radius. Call from a worker thread.
pub fn load_blurred_bytes(
    cache_key: &str,
    bytes: &[u8],
    target: (u32, u32),
    radius: u32,
) -> Option<Pixels> {
    let (target_w, target_h) = (target.0.max(1), target.1.max(1));
    let key = (PathBuf::from(cache_key), target_w, target_h, radius);
    let cache = CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    if let Some(pixels) = cache.lock().ok()?.get(&key).cloned() {
        return Some(pixels);
    }
    if bytes.len() > 64 * 1024 * 1024 {
        return None;
    }
    let mut reader = image::ImageReader::new(std::io::Cursor::new(bytes))
        .with_guessed_format()
        .ok()?;
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(8192);
    limits.max_image_height = Some(8192);
    limits.max_alloc = Some(256 * 1024 * 1024);
    reader.limits(limits);
    let decoded = reader.decode().ok()?;
    let pixels = if radius == 0 {
        let rgba = cover(&decoded, target_w, target_h, FilterType::Lanczos3);
        Pixels {
            width: rgba.width(),
            height: rgba.height(),
            rgba: rgba.into_raw(),
        }
    } else {
        // Blur is applied at the small size, so the sigma shrinks with it to keep the same look.
        let small = cover(
            &decoded,
            (target_w / BLUR_DIVISOR).max(1),
            (target_h / BLUR_DIVISOR).max(1),
            FilterType::Triangle,
        );
        let blurred = image::imageops::blur(&small, radius as f32 / BLUR_DIVISOR as f32);
        Pixels {
            width: blurred.width(),
            height: blurred.height(),
            rgba: blurred.into_raw(),
        }
    };
    if let Ok(mut entries) = cache.lock() {
        // One size per source and radius: a stale window size is dropped, so RAM stays bounded.
        entries.retain(|(path, w, h, r), _| {
            path != &key.0 || r != &key.3 || (*w, *h) == (target_w, target_h)
        });
        if entries.len() >= 4 {
            entries.clear();
        }
        entries.insert(key, pixels.clone());
    }
    Some(pixels)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accent_selects_a_vivid_mid_tone() {
        let mut rgba = vec![0u8; 32 * 4];
        for pixel in rgba.as_chunks_mut::<4>().0.iter_mut() {
            pixel.copy_from_slice(&[120, 120, 120, 255]);
        }
        rgba[0..4].copy_from_slice(&[220, 32, 46, 255]);
        assert_eq!(
            accent(&Pixels {
                width: 32,
                height: 1,
                rgba
            }),
            (220, 32, 46)
        );
    }
}
