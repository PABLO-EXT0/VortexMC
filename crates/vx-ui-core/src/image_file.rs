//! Loads image files for Slint through the workspace `image` crate.
//!
//! Slint decodes PNG and JPEG on its own. WebP and GIF need the `image` crate, so every UI
//! crate goes through here instead of `slint::Image::load_from_path`. This keeps Slint's
//! `image-default-formats` (which pulls in AVIF, EXR and TIFF codecs) out of the build.

use std::path::Path;

/// Decode an image file into a Slint image. Call on the UI thread. Missing or undecodable files give `None`.
pub fn load_image(path: impl AsRef<Path>) -> Option<slint::Image> {
    let mut reader = image::ImageReader::open(path.as_ref())
        .ok()?
        .with_guessed_format()
        .ok()?;
    reader.limits(image::Limits::default());
    let rgba = reader.decode().ok()?.into_rgba8();
    let (width, height) = rgba.dimensions();
    let buffer = slint::SharedPixelBuffer::<slint::Rgba8Pixel>::clone_from_slice(
        rgba.as_raw(),
        width,
        height,
    );
    Some(slint::Image::from_rgba8(buffer))
}
