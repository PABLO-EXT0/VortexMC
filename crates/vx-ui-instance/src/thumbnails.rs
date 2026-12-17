//! Row thumbnails. slint::Image is not Send, so call this on the UI thread only.
use crate::model::ContentItem;

/// One image per row. An empty or unreadable icon gives an empty image,
/// so the page's fallback glyph shows through.
pub fn load_thumbnails(items: &[ContentItem]) -> Vec<slint::Image> {
    items
        .iter()
        .map(|item| {
            if item.icon.is_empty() {
                slint::Image::default()
            } else {
                vx_ui_core::image_file::load_image(&item.icon).unwrap_or_default()
            }
        })
        .collect()
}
