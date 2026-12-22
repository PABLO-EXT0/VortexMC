//! Instance pictures: covers, mod icons and row thumbnails. Decoding (`Pictures::decode`,
//! `decode_source`) is safe on a worker thread and returns owned pixels. `slint::Image` is built only
//! on the UI thread (`Pictures::image`, `source_image`).
use crate::model::{ContentItem, InstanceViewModel};
use std::collections::HashMap;
use std::path::Path;

/// Row thumbnails are drawn at 56 px (2x = 112). Covers and mod icons on the page use the same side.
const THUMB_SIDE: u32 = 112;

/// Decoded RGBA pixels. `SharedPixelBuffer` is `Send`, so a worker can build it.
pub type Pixels = slint::SharedPixelBuffer<slint::Rgba8Pixel>;

/// Decodes a picture file to `side` px. Safe on any thread.
/// Empty sources, bundled fixture keys and files over the cover size limits give `None`.
/// A refused file is never handed to another loader, so the limits cannot be bypassed.
pub fn decode_source(source: &str, side: u32) -> Option<Pixels> {
    if source.is_empty() || source.starts_with(BUNDLED_PREFIX) {
        return None;
    }
    let path = Path::new(source);
    if !vx_ui_skin::cover::within_limits(path) {
        return None;
    }
    vx_ui_core::imgcache::load_pixels(path, side)
}

/// Every picture an instance page shows (cover, mod and pack icons), decoded on a worker thread.
/// The UI thread then calls `image` for each row; nothing is read from disk there.
#[derive(Clone, Default)]
pub struct Pictures {
    pixels: HashMap<String, Pixels>,
}

impl Pictures {
    /// Collects unique picture paths from a view model without reading or decoding them.
    pub fn sources(vm: &InstanceViewModel) -> Vec<String> {
        let rows = vm
            .mods
            .iter()
            .chain(&vm.resource_packs)
            .chain(&vm.shaders)
            .map(|item: &ContentItem| item.icon_path.as_str());
        let mut seen = HashMap::new();
        for source in std::iter::once(vm.cover.as_str()).chain(rows) {
            if !source.is_empty() {
                seen.entry(source.to_owned()).or_insert(());
            }
        }
        seen.into_keys().collect()
    }

    /// Decodes the cover and every row icon of `vm`, for all three content tabs. Safe on a worker.
    pub fn decode(vm: &InstanceViewModel) -> Self {
        Self::decode_sources(&Self::sources(vm))
    }

    /// Decodes a compact path list gathered from a model. Safe on a worker thread.
    pub fn decode_sources(sources: &[String]) -> Self {
        let mut pixels = HashMap::new();
        for source in sources {
            if let Some(decoded) = decode_source(source, THUMB_SIDE) {
                pixels.insert(source.to_string(), decoded);
            }
        }
        Self { pixels }
    }

    /// The image for a source string. Call on the UI thread only; it wraps pixels already decoded.
    /// A source that was not decoded (empty, unreadable, refused) gives an empty image, so the page's
    /// fallback glyph shows through.
    pub fn image(&self, source: &str) -> slint::Image {
        if source.is_empty() {
            return slint::Image::default();
        }
        if let Some(image) = bundled_image(source) {
            return image;
        }
        self.pixels
            .get(source)
            .cloned()
            .map(slint::Image::from_rgba8)
            .unwrap_or_default()
    }
}

/// Screenshot fixtures only: bundled wallpapers stand in for world, screenshot, server and cover art.
/// A fixture image is named `bundled:<key>`; anything else is a file path.
pub const BUNDLED_PREFIX: &str = "bundled:";

const BUNDLED: &[(&str, &[u8])] = &[
    (
        "lakeside",
        include_bytes!("../../vx-home/assets/wallpapers/lakeside.webp"),
    ),
    (
        "aurora",
        include_bytes!("../../vx-home/assets/wallpapers/aurora.webp"),
    ),
    (
        "tropical-cove",
        include_bytes!("../../vx-home/assets/wallpapers/tropical-cove.webp"),
    ),
];

thread_local! {
    static BUNDLED_CACHE: std::cell::RefCell<std::collections::HashMap<&'static str, slint::Image>> =
        std::cell::RefCell::new(std::collections::HashMap::new());
}

/// The image for a `bundled:` key, decoded once per thread. None for other keys.
pub fn bundled_image(key: &str) -> Option<slint::Image> {
    let key = key.strip_prefix(BUNDLED_PREFIX)?;
    BUNDLED_CACHE.with(|cache| {
        if let Some(image) = cache.borrow().get(key) {
            return Some(image.clone());
        }
        let (name, bytes) = BUNDLED.iter().find(|(name, _)| *name == key)?;
        // The fixture needs a small cover, never a full-resolution wallpaper per list item.
        let fitted = vx_ui_skin::wallpaper::load_blurred_bytes(
            &format!("fixture:{name}"),
            bytes,
            (640, 360),
            0,
        )?;
        let image = slint::Image::from_rgba8(Pixels::clone_from_slice(
            &fitted.rgba,
            fitted.width,
            fitted.height,
        ));
        cache.borrow_mut().insert(*name, image.clone());
        Some(image)
    })
}

/// A cover or thumbnail from a source string, built on the calling thread: a bundled fixture key or a
/// file path decoded to `side` px. Used where the picture is not decoded ahead (UI thread only).
pub fn source_image(source: &str, side: u32) -> slint::Image {
    if source.is_empty() {
        return slint::Image::default();
    }
    if let Some(image) = bundled_image(source) {
        return image;
    }
    decode_source(source, side)
        .map(slint::Image::from_rgba8)
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_and_unreadable_sources_decode_to_nothing() {
        assert!(decode_source("", THUMB_SIDE).is_none());
        assert!(decode_source("/nonexistent/vx-icon.png", THUMB_SIDE).is_none());
        assert!(decode_source("bundled:lakeside", THUMB_SIDE).is_none());
    }

    #[test]
    fn a_page_without_decoded_pictures_gets_empty_images() {
        let pictures = Pictures::default();
        assert_eq!(pictures.image("").size().width, 0);
        assert_eq!(pictures.image("/nonexistent/vx-icon.png").size().width, 0);
    }

    #[test]
    fn sources_are_unique_across_cover_and_all_content_tabs() {
        let vm = InstanceViewModel {
            cover: "cover.png".into(),
            mods: vec![ContentItem {
                icon_path: "shared.png".into(),
                ..Default::default()
            }],
            resource_packs: vec![ContentItem {
                icon_path: "shared.png".into(),
                ..Default::default()
            }],
            shaders: vec![ContentItem {
                icon_path: "shader.png".into(),
                ..Default::default()
            }],
            ..Default::default()
        };
        let mut sources = Pictures::sources(&vm);
        sources.sort();
        assert_eq!(
            sources,
            vec![
                "cover.png".to_owned(),
                "shader.png".to_owned(),
                "shared.png".to_owned()
            ]
        );
    }
}
