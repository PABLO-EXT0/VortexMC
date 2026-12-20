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
/// Instances page: the hero cover (the 620 px hero column, drawn up to 1.11x zoom over a ~1000 px height).
pub const HERO_COVER: (u32, u32) = (720, 1120);
/// Small square thumbnails: instance page header, mod icons, content rows.
pub const SMALL_THUMB: (u32, u32) = (56, 56);
/// Discover result tiles (result_card.slint, 52 x 52).
pub const DISCOVER_ICON: (u32, u32) = (52, 52);
/// Horizon cover tile (horizon.slint, 56 px; 44 px in compact mode).
pub const HORIZON_COVER: (u32, u32) = (56, 56);

/// Largest file read for cover art.
const MAX_BYTES: u64 = 32 * 1024 * 1024;

/// Decoded RGBA pixels. `SharedPixelBuffer` is `Send`, so a worker thread can build it.
pub type Pixels = slint::SharedPixelBuffer<slint::Rgba8Pixel>;

/// Why a picture did not decode.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CoverError {
    /// The file is larger than `MAX_BYTES`, or its pixel size or allocation is over the limits.
    /// Never retried through another decoder.
    Refused,
    /// This build's decoder does not know the format. Slint's own loader may still read it (UI thread only).
    Unsupported,
    /// Missing, unreadable or corrupt.
    Unreadable,
}

/// Largest width or height of a decoded cover, in pixels.
const MAX_SIDE_PX: u32 = 8192;
/// Largest decoder allocation for a cover, in bytes.
const MAX_ALLOC: u64 = 256 * 1024 * 1024;

/// Size limits applied on every decode path, so a huge picture cannot get around them.
fn limits() -> image::Limits {
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(MAX_SIDE_PX);
    limits.max_image_height = Some(MAX_SIDE_PX);
    limits.max_alloc = Some(MAX_ALLOC);
    limits
}

/// True when `path` is a regular file within the cover size limits (file size, pixel size and
/// allocation). Reads only the file metadata and header, so it is cheap to call before a decode
/// on any thread. A file that fails this check must not be decoded by any other loader.
pub fn within_limits(path: &Path) -> bool {
    let Ok(metadata) = std::fs::metadata(path) else {
        return false;
    };
    if !metadata.is_file() || metadata.len() > MAX_BYTES {
        return false;
    }
    let Ok(reader) = ImageReader::open(path).and_then(|r| r.with_guessed_format()) else {
        return false;
    };
    let Ok((width, height)) = reader.into_dimensions() else {
        return false;
    };
    width <= MAX_SIDE_PX
        && height <= MAX_SIDE_PX
        && u64::from(width) * u64::from(height) * 4 <= MAX_ALLOC
}

/// Decode `path` cover-fitted to exactly `size` (aspect kept, centre crop, Lanczos3 both ways).
/// Safe on any thread: it returns owned pixels, not a `slint::Image`.
pub fn decode_cover_pixels(path: &Path, size: (u32, u32)) -> Result<Pixels, CoverError> {
    let metadata = std::fs::metadata(path).map_err(|_| CoverError::Unreadable)?;
    if !metadata.is_file() {
        return Err(CoverError::Unreadable);
    }
    if metadata.len() > MAX_BYTES {
        return Err(CoverError::Refused);
    }
    let mut reader = ImageReader::open(path)
        .and_then(|r| r.with_guessed_format())
        .map_err(|_| CoverError::Unreadable)?;
    reader.limits(limits());
    let decoded = reader.decode().map_err(|e| match e {
        image::ImageError::Limits(_) => CoverError::Refused,
        image::ImageError::Unsupported(_) => CoverError::Unsupported,
        _ => CoverError::Unreadable,
    })?;
    let (width, height) = size;
    let rgba = if decoded.dimensions() == (width, height) {
        decoded.to_rgba8()
    } else {
        decoded
            .resize_to_fill(width, height, FilterType::Lanczos3)
            .to_rgba8()
    };
    Ok(Pixels::clone_from_slice(
        rgba.as_raw(),
        rgba.width(),
        rgba.height(),
    ))
}

/// A decoded picture plus the source it came from, so the UI thread can fall back to Slint's loader.
/// Build it on a worker with `decode`, then call `into_image` inside `upgrade_in_event_loop`.
#[derive(Clone)]
pub struct Picture {
    pub source: String,
    pub pixels: Result<Pixels, CoverError>,
}

impl Picture {
    /// Decode `source` (a file path) cover-fitted to `size`. Safe on a worker thread.
    pub fn decode(source: &str, size: (u32, u32)) -> Self {
        let pixels = if source.is_empty() {
            Err(CoverError::Unreadable)
        } else {
            decode_cover_pixels(Path::new(source), size)
        };
        Self {
            source: source.to_string(),
            pixels,
        }
    }

    /// Wrap the pixels for Slint. Call on the UI thread only.
    /// Slint's loader runs only for `Unsupported` (it has no size limits, so it must not see a refused file).
    pub fn into_image(self) -> Option<slint::Image> {
        match self.pixels {
            Ok(pixels) => Some(slint::Image::from_rgba8(pixels)),
            Err(CoverError::Unsupported) => {
                slint::Image::load_from_path(Path::new(&self.source)).ok()
            }
            Err(_) => None,
        }
    }
}

/// Cover-fit an RGBA buffer already in memory (for example a custom icon sent as a data URI).
/// Safe on a worker thread.
pub fn fit_rgba(rgba: Vec<u8>, width: u32, height: u32, size: (u32, u32)) -> Option<Pixels> {
    let source = image::RgbaImage::from_raw(width, height, rgba)?;
    let fitted = if (width, height) == size {
        source
    } else {
        image::DynamicImage::ImageRgba8(source)
            .resize_to_fill(size.0, size.1, FilterType::Lanczos3)
            .to_rgba8()
    };
    Some(Pixels::clone_from_slice(
        fitted.as_raw(),
        fitted.width(),
        fitted.height(),
    ))
}

/// Cover-fitted decode at `size` on the calling thread. Prefer `Picture::decode` on a worker for lists.
/// Call on the UI thread: `slint::Image` is not Send.
pub fn cover_image(path: &str, size: (u32, u32)) -> Option<slint::Image> {
    Picture::decode(path, size).into_image()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write_png(name: &str, width: u32, height: u32) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("vx-cover-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join(name);
        image::RgbaImage::new(width, height).save(&path).unwrap();
        path
    }

    #[test]
    fn a_picture_over_the_pixel_limit_is_refused_and_never_handed_to_slint() {
        // 8193 px wide is one over the 8192 limit. The file itself is tiny, so only the limit stops it.
        let path = write_png("too-wide.png", 8193, 1);
        assert_eq!(
            decode_cover_pixels(&path, (16, 16)).unwrap_err(),
            CoverError::Refused
        );
        let picture = Picture::decode(&path.to_string_lossy(), (16, 16));
        assert!(picture.clone().into_image().is_none());
        assert_eq!(picture.pixels.unwrap_err(), CoverError::Refused);
    }

    #[test]
    fn a_normal_picture_decodes_to_the_requested_size_off_the_ui_thread() {
        let path = write_png("small.png", 40, 20);
        let pixels = std::thread::spawn({
            let path = path.clone();
            move || decode_cover_pixels(&path, (16, 16)).unwrap()
        })
        .join()
        .unwrap();
        assert_eq!((pixels.width(), pixels.height()), (16, 16));
    }

    #[test]
    fn within_limits_refuses_an_oversized_picture_before_any_decode() {
        assert!(within_limits(&write_png("limit-ok.png", 40, 20)));
        assert!(!within_limits(&write_png("limit-wide.png", 8193, 1)));
        assert!(!within_limits(Path::new("/nonexistent/vx-cover.png")));
    }

    #[test]
    fn a_missing_file_is_unreadable() {
        assert_eq!(
            decode_cover_pixels(Path::new("/nonexistent/vx-cover.png"), (16, 16)).unwrap_err(),
            CoverError::Unreadable
        );
    }
}
