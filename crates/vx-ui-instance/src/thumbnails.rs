//! Row thumbnails. slint::Image is not Send, so call this on the UI thread only.
use crate::model::ContentItem;

/// Row thumbnails are drawn at 56 px (2x = 112).
const THUMB_SIDE: u32 = 112;

/// One image per row. An empty or unreadable icon gives an empty image,
/// so the page's fallback glyph shows through.
pub fn load_thumbnails(items: &[ContentItem]) -> Vec<slint::Image> {
    items
        .iter()
        .map(|item| {
            if item.icon.is_empty() {
                slint::Image::default()
            } else {
                vx_ui_core::imgcache::load_image(std::path::Path::new(&item.icon), THUMB_SIDE)
                    .unwrap_or_default()
            }
        })
        .collect()
}
