//! Row thumbnails. slint::Image is not Send, so call this on the UI thread only.
use crate::model::ContentItem;

/// Row thumbnails are drawn at 56 px (2x = 112).
const THUMB_SIDE: u32 = 112;

/// One image per row, decoded from `icon_path`. An empty or unreadable path gives an empty image,
/// so the page's fallback glyph shows through.
pub fn load_thumbnails(items: &[ContentItem]) -> Vec<slint::Image> {
    items
        .iter()
        .map(|item| {
            if item.icon_path.is_empty() {
                slint::Image::default()
            } else {
                vx_ui_core::imgcache::load_image(std::path::Path::new(&item.icon_path), THUMB_SIDE)
                    .unwrap_or_default()
            }
        })
        .collect()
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
        "cherry-dusk",
        include_bytes!("../../vx-home/assets/wallpapers/cherry-dusk.webp"),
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
        let image = slint::Image::load_from_data(bytes, Some("webp")).ok()?;
        cache.borrow_mut().insert(*name, image.clone());
        Some(image)
    })
}

/// A cover or thumbnail from a source string: a bundled fixture key or a file path (decoded to `side` px).
pub fn source_image(source: &str, side: u32) -> slint::Image {
    if source.is_empty() {
        return slint::Image::default();
    }
    if let Some(image) = bundled_image(source) {
        return image;
    }
    vx_ui_core::imgcache::load_image(std::path::Path::new(source), side).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(icon_path: &str) -> ContentItem {
        ContentItem {
            id: "a.jar".into(),
            file: "a.jar".into(),
            name: "A".into(),
            version: String::new(),
            game_version: String::new(),
            enabled: true,
            icon: "/modicon/token/iid/a.jar".into(),
            icon_path: icon_path.into(),
            ..Default::default()
        }
    }

    #[test]
    fn rows_without_a_readable_path_get_an_empty_image() {
        let items = [row(""), row("/nonexistent/vx-icon.png")];
        let images = load_thumbnails(&items);
        assert_eq!(images.len(), 2);
        assert!(images.iter().all(|image| image.size().width == 0));
    }
}
