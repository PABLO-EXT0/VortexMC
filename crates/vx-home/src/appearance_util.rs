//! Small helpers shared by the appearance service: image decoding and the clock.

use crate::appearance::fs_error;
use std::path::Path;
use vx_core::{VxError, VxResult};

const MAX_IMAGE: u32 = 2560;

pub(crate) fn now_seconds() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() as i64)
}

/// Largest side accepted; 8192² RGBA is 256 MiB, inside the 512 MiB decode allocation cap.
pub(crate) const MAX_DIMENSION: u32 = 8192;

pub(crate) fn decode_small(path: &Path) -> VxResult<image::DynamicImage> {
    let file = std::fs::File::open(path).map_err(fs_error)?;
    let mut reader = image::ImageReader::new(std::io::BufReader::new(file))
        .with_guessed_format()
        .map_err(|e| VxError::validation(format!("Invalid image: {e}")))?;
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(MAX_DIMENSION);
    limits.max_image_height = Some(MAX_DIMENSION);
    limits.max_alloc = Some(512 * 1024 * 1024);
    reader.limits(limits);
    let image = reader
        .decode()
        .map_err(|e| VxError::validation(format!("Could not decode image: {e}")))?;
    Ok(if image.width().max(image.height()) > MAX_IMAGE {
        image.thumbnail(MAX_IMAGE, MAX_IMAGE)
    } else {
        image
    })
}
