//! Bounded wallpaper decoding for the window backdrop. Call from a worker thread.
use image::imageops::{self, FilterType};
use std::path::Path;

/// The sharp backdrop never needs more than a 1920x1080 picture.
const SHARP_MAX: (u32, u32) = (1920, 1080);
/// The blurred copy is made at quarter scale and stretched back up when Slint draws it.
const BLUR_SCALE: u32 = 4;
/// Sigma 18 at full size, scaled to the quarter-size copy.
const BLUR_SIGMA: f32 = 18.0 / BLUR_SCALE as f32;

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

/// Decode a wallpaper file once into a backdrop. Call from a worker thread.
pub fn load_backdrop(path: &Path) -> Option<Backdrop> {
    let metadata = std::fs::metadata(path).ok()?;
    if !metadata.is_file() || metadata.len() > 64 * 1024 * 1024 {
        return None;
    }
    let bytes = std::fs::read(path).ok()?;
    decode_backdrop(&bytes)
}

/// Decode bundled or downloaded image bytes once into a backdrop. Call from a worker thread.
pub fn decode_backdrop(bytes: &[u8]) -> Option<Backdrop> {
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
    // Only shrink: a small picture stays at its own size instead of being inflated to 1920x1080.
    let decoded = reader.decode().ok()?;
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
}
