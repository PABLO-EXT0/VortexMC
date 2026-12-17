//! Bounded wallpaper decoding and cached backdrop blur. Call from a worker thread.
use image::imageops::FilterType;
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
/// Largest decoded wallpaper; bundled art is stored at this size.
const WALLPAPER_MAX_WIDTH: u32 = 2560;
const WALLPAPER_MAX_HEIGHT: u32 = 1440;

static CACHE: OnceLock<Mutex<HashMap<(PathBuf, u32), Pixels>>> = OnceLock::new();

/// Decode a wallpaper path and pre-blur it for glass panels. Call from a worker thread.
pub fn load_blurred(path: &Path, radius: u32) -> Option<Pixels> {
    let metadata = std::fs::metadata(path).ok()?;
    if !metadata.is_file() || metadata.len() > 64 * 1024 * 1024 {
        return None;
    }
    let bytes = std::fs::read(path).ok()?;
    load_blurred_bytes(&path.to_string_lossy(), &bytes, radius)
}

/// Decode bundled or downloaded image bytes and cache the result by caller supplied stable key.
pub fn load_blurred_bytes(cache_key: &str, bytes: &[u8], radius: u32) -> Option<Pixels> {
    let key = (PathBuf::from(cache_key), radius);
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
    let image = reader.decode().ok()?;
    // Fit inside 2560x1440 (covers 1920x1080 at 1.33x HiDPI) with Lanczos3 so upscaled sources stay smooth.
    let image = image
        .resize(
            WALLPAPER_MAX_WIDTH,
            WALLPAPER_MAX_HEIGHT,
            FilterType::Lanczos3,
        )
        .to_rgba8();
    let (width, height) = (image.width(), image.height());
    let rgba = if radius == 0 {
        image.into_raw()
    } else {
        image::imageops::blur(&image, radius as f32).into_raw()
    };
    let pixels = Pixels {
        width,
        height,
        rgba,
    };
    if let Ok(mut entries) = cache.lock() {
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
