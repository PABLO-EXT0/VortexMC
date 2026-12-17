//! Cover and icon art decoded to the canvas size it is drawn at. Slint's software renderer scales
//! images with nearest-neighbour, so a picture drawn at another size looks blocky. Decoding it at
//! its drawn size (canvas px x 1.0, the 1920x1080 design canvas) keeps it smooth and also keeps RAM
//! small: a 4000x3000 cover is no longer held at full size.
use image::imageops::FilterType;
use image::{GenericImageView, ImageReader};
use std::path::Path;

/// Home: the selected card (HomeStyle.selected-width x card-height). Compact cards reuse this decode.
pub const HOME_COVER: (u32, u32) = (540, 398);
/// Home: the instance icon tile (HomeInstanceCard, 50 x 50).
pub const HOME_ICON: (u32, u32) = (50, 50);
/// Instances page: the card cover band (InstanceStyle.card-width x card-cover-height).
pub const INSTANCE_CARD_COVER: (u32, u32) = (416, 158);
/// Small square thumbnails: instance page header, mod icons, content rows.
pub const SMALL_THUMB: (u32, u32) = (56, 56);
/// Discover result tiles (result_card.slint, 52 x 52).
pub const DISCOVER_ICON: (u32, u32) = (52, 52);
/// Horizon cover tile (horizon.slint, 56 px; 44 px in compact mode).
pub const HORIZON_COVER: (u32, u32) = (56, 56);

/// Largest file read for cover art.
const MAX_BYTES: u64 = 32 * 1024 * 1024;

/// Decode `path` cover-fitted to exactly `size` (aspect kept, centre crop, Lanczos3 both ways).
/// Returns `None` when the file cannot be read or decoded; callers fall back to Slint's own loader.
pub fn decode_cover(path: &Path, size: (u32, u32)) -> Option<slint::Image> {
    let metadata = std::fs::metadata(path).ok()?;
    if !metadata.is_file() || metadata.len() > MAX_BYTES {
        return None;
    }
    let mut reader = ImageReader::open(path).ok()?.with_guessed_format().ok()?;
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(8192);
    limits.max_image_height = Some(8192);
    limits.max_alloc = Some(256 * 1024 * 1024);
    reader.limits(limits);
    let decoded = reader.decode().ok()?;
    let (width, height) = size;
    let rgba = if decoded.dimensions() == (width, height) {
        decoded.to_rgba8()
    } else {
        decoded
            .resize_to_fill(width, height, FilterType::Lanczos3)
            .to_rgba8()
    };
    let buffer = slint::SharedPixelBuffer::<slint::Rgba8Pixel>::clone_from_slice(
        rgba.as_raw(),
        rgba.width(),
        rgba.height(),
    );
    Some(slint::Image::from_rgba8(buffer))
}

/// Cover-fit an RGBA buffer already in memory (for example a custom icon sent as a data URI).
pub fn cover_from_rgba(
    rgba: Vec<u8>,
    width: u32,
    height: u32,
    size: (u32, u32),
) -> Option<slint::Image> {
    let source = image::RgbaImage::from_raw(width, height, rgba)?;
    let fitted = if (width, height) == size {
        source
    } else {
        image::DynamicImage::ImageRgba8(source)
            .resize_to_fill(size.0, size.1, FilterType::Lanczos3)
            .to_rgba8()
    };
    Some(slint::Image::from_rgba8(
        slint::SharedPixelBuffer::clone_from_slice(
            fitted.as_raw(),
            fitted.width(),
            fitted.height(),
        ),
    ))
}

/// Cover-fitted decode at `size`, or Slint's own loader when our decoder cannot read the file
/// (for example a format this build does not enable). Call on the UI thread: `slint::Image` is not Send.
pub fn cover_image(path: &str, size: (u32, u32)) -> Option<slint::Image> {
    if path.is_empty() {
        return None;
    }
    decode_cover(Path::new(path), size)
        .or_else(|| slint::Image::load_from_path(Path::new(path)).ok())
}
