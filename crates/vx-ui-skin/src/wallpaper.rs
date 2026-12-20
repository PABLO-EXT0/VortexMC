//! Bounded wallpaper decoding and cached backdrop blur. Call from a worker thread.
use image::imageops::{self, FilterType};
use image::{DynamicImage, RgbaImage};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

#[path = "dominant.rs"]
pub mod dominant;

/// The sharp backdrop of `load_backdrop` / `decode_backdrop` never needs more than a 1920x1080 picture.
const SHARP_MAX: (u32, u32) = (1920, 1080);
/// The blurred copy of `decode_backdrop` is made at quarter scale and stretched back up when Slint draws it.
const BLUR_SCALE: u32 = 4;
/// Sigma 18 at full size, scaled to the quarter-size copy.
const BLUR_SIGMA: f32 = 18.0 / BLUR_SCALE as f32;
/// Largest sharp copy kept in RAM, so 4K and HiDPI windows are not upscaled blockily.
/// 3840x2160 RGBA is about 33 MB.
pub const MAX_TARGET: (u32, u32) = (3840, 2160);
/// Blurred copies are stored at 1/BLUR_DIVISOR of the sharp size: blur hides the detail anyway.
const BLUR_DIVISOR: u32 = 4;
/// Files above this size are refused before they are read.
const MAX_FILE_BYTES: u64 = 64 * 1024 * 1024;

#[derive(Clone)]
pub struct Pixels {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

/// A wallpaper decoded once: the sharp picture and its quarter-size blurred copy for glass panels.
pub struct Backdrop {
    pub sharp: Pixels,
    pub blurred: Pixels,
}

/// Cache key: the caller's stable key, the target width and height, and the blur radius.
type CacheKey = (PathBuf, u32, u32, u32);
static CACHE: OnceLock<Mutex<HashMap<CacheKey, Pixels>>> = OnceLock::new();

/// The wallpaper's dominant vivid colour (see `dominant`): the hue that covers the most area wins, so a
/// large sky or lawn beats a few small vivid details. Falls back to the Ember default for grey pictures.
pub fn accent(pixels: &Pixels) -> (u8, u8, u8) {
    let rgb = pixels
        .rgba
        .as_chunks::<4>()
        .0
        .iter()
        .map(|px| [px[0], px[1], px[2]]);
    dominant::dominant_rgb(rgb).unwrap_or(dominant::FALLBACK_RGB)
}

/// Glass tone: the blurred copy gets 1.25x saturation and a slight lift, so frosted panels read rich, not muddy grey.
fn glass_tone(rgba: &mut RgbaImage) {
    const SATURATION: f32 = 1.25;
    const LIFT: f32 = 0.04;
    for px in rgba.pixels_mut() {
        let [r, g, b, a] = px.0;
        let (r, g, b) = (r as f32, g as f32, b as f32);
        let luma = 0.2126 * r + 0.7152 * g + 0.0722 * b;
        let tone = |c: f32| {
            let saturated = luma + (c - luma) * SATURATION;
            (saturated + (255.0 - saturated) * LIFT)
                .round()
                .clamp(0.0, 255.0) as u8
        };
        *px = image::Rgba([tone(r), tone(g), tone(b), a]);
    }
}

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

/// Decodes image bytes with the shared size and allocation limits. `None` for oversized or unreadable input.
fn decode_limited(bytes: &[u8]) -> Option<DynamicImage> {
    if bytes.len() as u64 > MAX_FILE_BYTES {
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
    reader.decode().ok()
}

/// Reads a wallpaper file that is a regular file and within the size limit. `None` otherwise.
fn read_limited(path: &Path) -> Option<Vec<u8>> {
    let metadata = std::fs::metadata(path).ok()?;
    if !metadata.is_file() || metadata.len() > MAX_FILE_BYTES {
        return None;
    }
    std::fs::read(path).ok()
}

/// Cover-fits `image` to exactly `width` x `height` (aspect kept, centre crop). Smaller sources are
/// upscaled with the same filter: Slint's software renderer scales images with nearest-neighbour,
/// so the copy must already be at its drawn pixel size to stay smooth.
fn cover(image: &DynamicImage, width: u32, height: u32, filter: FilterType) -> RgbaImage {
    image.resize_to_fill(width, height, filter).to_rgba8()
}

/// Adds a light unsharp mask to bundled art only. The Lanczos3 cover resize softens fine edges,
/// so bundled keys (prefix `bundled-`) get it back. User wallpapers (`file-`) and any other key
/// are returned untouched.
fn sharpen_if_bundled(cache_key: &str, rgba: RgbaImage) -> RgbaImage {
    if cache_key.starts_with("bundled-") {
        imageops::unsharpen(&rgba, 1.2, 2)
    } else {
        rgba
    }
}

/// Load a wallpaper file once into a backdrop. Call from a worker thread.
pub fn load_backdrop(path: &Path) -> Option<Backdrop> {
    decode_backdrop(&read_limited(path)?)
}

/// Decode bundled or downloaded image bytes once into a backdrop. Call from a worker thread.
pub fn decode_backdrop(bytes: &[u8]) -> Option<Backdrop> {
    // Only shrink: a small picture stays at its own size instead of being inflated to 1920x1080.
    let decoded = decode_limited(bytes)?;
    let sharp = if decoded.width() > SHARP_MAX.0 || decoded.height() > SHARP_MAX.1 {
        decoded.resize(SHARP_MAX.0, SHARP_MAX.1, FilterType::Triangle)
    } else {
        decoded
    }
    .to_rgba8();
    let (width, height) = sharp.dimensions();
    let quarter = imageops::thumbnail(
        &sharp,
        (width / BLUR_SCALE).max(1),
        (height / BLUR_SCALE).max(1),
    );
    let blurred = imageops::blur(&quarter, BLUR_SIGMA);
    Some(Backdrop {
        sharp: Pixels {
            width,
            height,
            rgba: sharp.into_raw(),
        },
        blurred: Pixels {
            width: blurred.width(),
            height: blurred.height(),
            rgba: blurred.into_raw(),
        },
    })
}

/// Decode a wallpaper path and pre-blur it for glass panels. Call from a worker thread.
/// `target` is the window's physical size (see `capped_target`); `radius` 0 gives the sharp copy.
pub fn load_blurred(path: &Path, target: (u32, u32), radius: u32) -> Option<Pixels> {
    let bytes = read_limited(path)?;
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
    let decoded = decode_limited(bytes)?;
    let pixels = if radius == 0 {
        let rgba = sharpen_if_bundled(
            cache_key,
            cover(&decoded, target_w, target_h, FilterType::Lanczos3),
        );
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
        let sigma = radius as f32 / BLUR_DIVISOR as f32;
        // Two passes (a full pass, then half-sigma) give a smoother, slightly wider falloff than one pass.
        let mut blurred = imageops::blur(&imageops::blur(&small, sigma), sigma * 0.5);
        glass_tone(&mut blurred);
        // Stretched back to the drawn size here (bilinear), so glass panels that crop it sample it 1:1.
        // Slint's software renderer would otherwise nearest-neighbour stretch the small copy.
        let full = imageops::resize(&blurred, target_w, target_h, FilterType::Triangle);
        Pixels {
            width: full.width(),
            height: full.height(),
            rgba: full.into_raw(),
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

    fn png(width: u32, height: u32) -> Vec<u8> {
        let source = image::RgbaImage::from_pixel(width, height, image::Rgba([200, 90, 40, 255]));
        let mut bytes = Vec::new();
        source
            .write_to(
                &mut std::io::Cursor::new(&mut bytes),
                image::ImageFormat::Png,
            )
            .expect("encode test png");
        bytes
    }

    #[test]
    fn glass_tone_adds_saturation_and_lifts_darks() {
        let mut tile = RgbaImage::from_pixel(1, 1, image::Rgba([100, 80, 60, 255]));
        glass_tone(&mut tile);
        let [r, g, b, a] = tile.get_pixel(0, 0).0;
        assert_eq!(a, 255);
        assert!(r - b > 100 - 60, "chroma grew: {r} {g} {b}");
        assert!(r > 100 && b > 60, "lifted: {r} {g} {b}");
    }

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

    #[test]
    fn blurred_copy_is_quarter_scale_and_keeps_aspect() {
        let backdrop = decode_backdrop(&png(800, 450)).expect("decodes");
        assert_eq!((backdrop.sharp.width, backdrop.sharp.height), (800, 450));
        assert_eq!(
            (backdrop.blurred.width, backdrop.blurred.height),
            (200, 112)
        );
        assert_eq!(backdrop.blurred.rgba.len(), 200 * 112 * 4);

        let wide = decode_backdrop(&png(1000, 300)).expect("decodes");
        assert_eq!((wide.blurred.width, wide.blurred.height), (250, 75));
    }

    #[test]
    fn oversized_sharp_copy_is_fitted_then_quartered() {
        let backdrop = decode_backdrop(&png(3840, 2160)).expect("decodes");
        assert_eq!((backdrop.sharp.width, backdrop.sharp.height), (1920, 1080));
        assert_eq!(
            (backdrop.blurred.width, backdrop.blurred.height),
            (480, 270)
        );
    }

    #[test]
    fn capped_target_keeps_aspect_within_the_limit() {
        assert_eq!(capped_target(1920, 1080), (1920, 1080));
        assert_eq!(capped_target(3840, 2160), (3840, 2160));
        assert_eq!(capped_target(7680, 4320), (3840, 2160));
        assert_eq!(capped_target(5120, 1440), (3840, 1080));
        assert_eq!(capped_target(0, 0), (1, 1));
    }

    #[test]
    fn blurred_bytes_match_the_target_size() {
        let bytes = png(640, 360);
        let sharp = load_blurred_bytes("merge-test-sharp", &bytes, (320, 180), 0).expect("sharp");
        assert_eq!((sharp.width, sharp.height), (320, 180));
        // The blur is upscaled back to the full target, so a glass panel samples it 1:1.
        let blur = load_blurred_bytes("merge-test-sharp", &bytes, (320, 180), 18).expect("blur");
        assert_eq!((blur.width, blur.height), (320, 180));
        assert_eq!(blur.rgba.len(), 320 * 180 * 4);
    }

    #[test]
    fn blurred_output_has_full_target_size_for_odd_targets() {
        let bytes = png(1000, 300);
        let blur = load_blurred_bytes("wallpaper-test-odd", &bytes, (333, 187), 12).expect("blur");
        assert_eq!((blur.width, blur.height), (333, 187));
        assert_eq!(blur.rgba.len(), 333 * 187 * 4);
    }

    #[test]
    fn only_bundled_keys_are_sharpened() {
        let mut edge = RgbaImage::new(8, 8);
        for (x, _, px) in edge.enumerate_pixels_mut() {
            let v = if x < 4 { 60 } else { 200 };
            *px = image::Rgba([v, v, v, 255]);
        }
        let untouched = sharpen_if_bundled("file-wallpaper.png", edge.clone());
        assert_eq!(untouched.as_raw(), edge.as_raw());
        let other = sharpen_if_bundled("other-key", edge.clone());
        assert_eq!(other.as_raw(), edge.as_raw());
        let sharpened = sharpen_if_bundled("bundled-1a2b", edge.clone());
        assert_ne!(sharpened.as_raw(), edge.as_raw());
    }
}
