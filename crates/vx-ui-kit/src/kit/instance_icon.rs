//! components/instance_icon.js: an instance's picture and the dialogs that change it. The `icon` field is a built-in
//! key, "custom" (the upload, `icon_data`) or empty (the cube). Glyph keys map to Lucide sprite names; block keys are
//! the pixel blocks of `icons.rs`. The picker's calls: `set_instance_icon(id, key)`, `upload_instance_icon(id, png)`.

use vx_ui_base::i18n::{t, t_with};

/// Key -> sprite name for the glyph set ("scroll" is Crit's scroll glyph, "cloth" a folded cloth).
pub const GLYPHS: [(&str, &str); 16] = [
    ("box", "box"),
    ("shirt", "shirt"),
    ("cloth", "layers"),
    ("scroll", "scroll-text"),
    ("flame", "flame"),
    ("hammer", "hammer"),
    ("circle", "circle"),
    ("triangle", "triangle"),
    ("star", "star"),
    ("hexagon", "hexagon"),
    ("diamond", "diamond"),
    ("heart", "heart"),
    ("cat", "cat"),
    ("ghost", "ghost"),
    ("zap", "zap"),
    ("gem", "gem"),
];

#[derive(Debug, Clone, PartialEq)]
pub enum Face {
    /// The uploaded picture (`icon_data`), drawn pixelated and cover-fit.
    Custom,
    Block(String),
    Glyph(&'static str),
}

/// The picture to draw: its upload, a block, a glyph, or the cube.
pub fn face(icon: &str, has_data: bool) -> Face {
    if icon == "custom" && has_data {
        return Face::Custom;
    }
    if vx_ui_base::icons::block_keys().contains(&icon) {
        return Face::Block(icon.into());
    }
    Face::Glyph(GLYPHS.iter().find(|g| g.0 == icon).map_or("box", |g| g.1))
}

/// Accessible/tooltip name of an icon key.
pub fn key_name(key: &str) -> String {
    t(&format!("instance_icon.{key}"))
}

/// Every key the picker offers: glyphs first, then blocks.
pub fn picker_keys() -> (Vec<&'static str>, Vec<&'static str>) {
    (
        GLYPHS.iter().map(|g| g.0).collect(),
        vx_ui_base::icons::block_keys(),
    )
}

#[derive(Debug, Clone, PartialEq)]
pub struct Tile {
    pub key: &'static str,
    pub name: String,
    pub pressed: bool,
}

pub fn tiles(keys: &[&'static str], current: &str) -> Vec<Tile> {
    keys.iter()
        .map(|k| Tile {
            key: k,
            name: key_name(k),
            pressed: *k == current,
        })
        .collect()
}

/// Buttons under the grids: upload, "use my picture" (only when one was uploaded; primary when in use), default.
#[derive(Debug, PartialEq)]
pub struct Actions {
    pub use_picture: Option<bool>,
}

pub fn actions(has_data: bool, icon: &str) -> Actions {
    Actions {
        use_picture: has_data.then(|| icon == "custom"),
    }
}

/// The call a tile / button makes: (method, key). The folder, saves and links are untouched.
pub fn set_call(key: &str) -> (&'static str, String) {
    ("set_instance_icon", key.into())
}

pub const UPLOAD_ACCEPT: [&str; 3] = ["image/png", "image/jpeg", "image/webp"];
/// The picture is re-encoded to a square this many pixels wide before upload.
pub const UPLOAD_SIDE: u32 = 128;

pub fn rename_title(name: &str) -> String {
    t_with("instance_icon.rename_title", &[("name", name)])
}

/// renameInstance: a changed, non-empty name is saved with `update_instance(id, {name})`.
pub fn rename_needs_save(answer: Option<&str>, current: &str) -> Option<String> {
    answer
        .filter(|n| !n.is_empty() && *n != current)
        .map(String::from)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn faces() {
        assert_eq!(face("custom", true), Face::Custom);
        assert_eq!(face("custom", false), Face::Glyph("box"));
        assert_eq!(face("anvil", false), Face::Block("anvil".into()));
        assert_eq!(face("cloth", false), Face::Glyph("layers"));
        assert_eq!(face("scroll", false), Face::Glyph("scroll-text"));
        assert_eq!(face("", false), Face::Glyph("box"));
        assert_eq!(face("nonsense", true), Face::Glyph("box"));
    }

    #[test]
    fn every_glyph_is_in_the_sprite_and_every_key_has_a_name() {
        vx_ui_base::i18n::set_locale("en");
        let (g, b) = picker_keys();
        assert_eq!((g.len(), b.len()), (16, 12));
        for k in g.iter().chain(b.iter()) {
            assert!(!key_name(k).starts_with("instance_icon."), "{k}");
        }
        for (_, sprite) in GLYPHS {
            assert!(vx_ui_base::icons::has(sprite), "{sprite}");
        }
    }

    #[test]
    fn tiles_mark_the_current_one() {
        vx_ui_base::i18n::set_locale("en");
        let (g, _) = picker_keys();
        let t = tiles(&g, "flame");
        assert_eq!(t.iter().filter(|x| x.pressed).count(), 1);
        assert!(t.iter().find(|x| x.key == "flame").unwrap().pressed);
        assert_eq!(tiles(&g, "").iter().filter(|x| x.pressed).count(), 0);
    }

    #[test]
    fn use_picture_button_only_with_an_upload() {
        assert_eq!(actions(false, "custom").use_picture, None);
        assert_eq!(actions(true, "custom").use_picture, Some(true));
        assert_eq!(actions(true, "box").use_picture, Some(false));
        assert_eq!(set_call("star"), ("set_instance_icon", "star".into()));
        assert_eq!(UPLOAD_SIDE, 128);
    }

    #[test]
    fn rename_saves_only_a_real_change() {
        assert_eq!(
            rename_needs_save(Some("New"), "Old").as_deref(),
            Some("New")
        );
        assert_eq!(rename_needs_save(Some("Old"), "Old"), None);
        assert_eq!(rename_needs_save(Some(""), "Old"), None);
        assert_eq!(rename_needs_save(None, "Old"), None);
        vx_ui_base::i18n::set_locale("en");
        assert!(rename_title("Pack").contains("Pack"));
    }
}
