//! The icon set: `components/icons.js` (Lucide sprite at assets/icons.svg, drawn at 16, 20 or 24 with the stroke
//! held at 1.5 px on screen), `block_icons.js` (twelve 16x16 pixel-art instance pictures) and `glyph.js` (a 5x5
//! mirrored mark drawn from a project id). Everything is returned as SVG text; the shell hands it to the renderer
//! at display size, so nothing is decoded larger than it is shown.

use std::collections::BTreeMap;
use std::sync::OnceLock;

pub static SPRITE: &str = include_str!("../../vx-ui/assets/web/assets/icons.svg");

struct Symbol {
    view_box: String,
    body: String,
}

fn symbols() -> &'static BTreeMap<String, Symbol> {
    static S: OnceLock<BTreeMap<String, Symbol>> = OnceLock::new();
    S.get_or_init(|| {
        let mut out = BTreeMap::new();
        let mut rest = SPRITE;
        while let Some(i) = rest.find("<symbol ") {
            let tag_end = rest[i..].find('>').map(|j| i + j).unwrap_or(rest.len());
            let tag = &rest[i..tag_end];
            let attr = |name: &str| {
                let k = format!("{name}=\"");
                tag.find(&k)
                    .and_then(|p| tag[p + k.len()..].split('"').next())
                    .map(String::from)
            };
            let close = rest[tag_end..]
                .find("</symbol>")
                .map(|j| tag_end + j)
                .unwrap_or(rest.len());
            if let (Some(id), Some(vb)) = (attr("id"), attr("viewBox")) {
                out.insert(
                    id,
                    Symbol {
                        view_box: vb,
                        body: rest[tag_end + 1..close].trim().to_string(),
                    },
                );
            }
            rest = &rest[(close + 9).min(rest.len())..];
        }
        out
    })
}

/// Every icon name in the sprite.
pub fn names() -> Vec<&'static str> {
    symbols().keys().map(String::as_str).collect()
}

pub fn has(name: &str) -> bool {
    symbols().contains_key(name)
}

/// The icon as a standalone SVG, `size` px square (16, 20 or 24; default 20), stroked in `color` (`currentColor`
/// in the sprite becomes that colour). The stroke is 36/size user units wide, which is 1.5 px on screen.
pub fn svg(name: &str, size: u32, color: &str) -> Option<String> {
    let s = symbols().get(name)?;
    let size = if matches!(size, 16 | 20 | 24) {
        size
    } else {
        20
    };
    Some(format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{size}\" height=\"{size}\" viewBox=\"{}\" fill=\"none\" stroke=\"{color}\" stroke-width=\"{}\" stroke-linecap=\"round\" stroke-linejoin=\"round\">{}</svg>",
        s.view_box,
        36.0 / size as f64,
        s.body
    ))
}

/// Prism's colour-coded look of an icon (own palette, no Prism art): (stroke colour, filled).
fn prism_colour(name: &str) -> Option<(&'static str, bool)> {
    Some(match name {
        "play" | "check" | "plus" | "zap" => ("#3fb950", false),
        "square" | "x" | "trash-2" => ("#e5534b", name == "square"),
        "settings" | "download" | "circle-help" | "refresh-cw" | "globe" | "info" | "monitor" => (
            "#4aa3e8",
            matches!(
                name,
                "settings" | "circle-help" | "globe" | "info" | "monitor"
            ),
        ),
        "pencil" | "flag" | "sun" | "bell" => ("#f0a030", name != "pencil"),
        "folder" | "hard-drive" => ("#e0b050", true),
        "box" | "layers" | "house" => ("#c0804a", true),
        "copy" | "upload" | "shield-check" | "heart" => {
            ("#58b86a", name != "copy" && name != "upload")
        }
        "user" | "compass" | "cpu" | "wrench" | "scroll-text" | "palette" | "external-link"
        | "rotate-ccw" | "search" => ("#b79bef", matches!(name, "user" | "palette" | "cpu")),
        _ => return None,
    })
}

pub fn has_prism_colour(name: &str) -> bool {
    prism_colour(name).is_some()
}

/// The icon in Prism's colours (stroke plus a soft fill for solid shapes); None for names without a colour.
pub fn prism_svg(name: &str, size: u32) -> Option<String> {
    let (c, fill) = prism_colour(name)?;
    let svg = svg(name, size, c)?;
    Some(if fill {
        svg.replacen(
            "fill=\"none\"",
            &format!("fill=\"{c}\" fill-opacity=\"0.3\""),
            1,
        )
    } else {
        svg
    })
}

pub use crate::block_art::{ART, PALETTE};

/// The twelve block keys, in the order `block_icons.js` lists them (`BLOCK_KEYS`).
pub fn block_keys() -> Vec<&'static str> {
    ART.iter().map(|(k, _)| *k).collect()
}

/// `blockSvg(key, size)`
pub fn block_svg(key: &str, size: u32) -> Option<String> {
    let (_, rects) = ART.iter().find(|(k, _)| *k == key)?;
    let mut s = format!("<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 16 16\" width=\"{size}\" height=\"{size}\" shape-rendering=\"crispEdges\">");
    for (x, y, w, h, c) in *rects {
        let fill = PALETTE
            .iter()
            .find(|(k, _)| k == c)
            .map(|(_, v)| *v)
            .unwrap_or("#000000");
        s.push_str(&format!(
            "<rect x=\"{x}\" y=\"{y}\" width=\"{w}\" height=\"{h}\" fill=\"{fill}\"/>"
        ));
    }
    s.push_str("</svg>");
    Some(s)
}

/// The VortexMC layout's tiles (drawn by a script kept on branch `python-archive`).
fn tile_png(key: &str) -> Option<&'static [u8]> {
    macro_rules! tiles {
        ($($k:literal),*) => {
            match key {
                $($k => Some(&include_bytes!(concat!("../../vx-ui/assets/blocks/", $k, ".png"))[..]),)*
                _ => None,
            }
        };
    }
    tiles!(
        "workbench",
        "enchanter",
        "chest",
        "furnace",
        "grass",
        "dirt",
        "stone",
        "ore",
        "crate",
        "bookshelf",
        "lantern",
        "anvil"
    )
}

/// A tile at twice the size it is shown at (the software renderer shrinks it without smoothing).
fn tile(key: &str, size: f32) -> Option<slint::Image> {
    let src = image::load_from_memory(tile_png(key)?).ok()?.to_rgba8();
    let side = ((size * 2.0) as u32).clamp(16, src.width());
    let out = image::imageops::resize(&src, side, side, image::imageops::FilterType::Triangle);
    Some(slint::Image::from_rgba8(slint::SharedPixelBuffer::<
        slint::Rgba8Pixel,
    >::clone_from_slice(
        &out, side, side
    )))
}

/// The picture of a block icon: the VortexMC layout's tile, else the pixel art.
pub fn block_image(key: &str, size: f32) -> slint::Image {
    if crate::skin::unified() {
        if let Some(i) = tile(key, size) {
            return i;
        }
    }
    block_svg(key, size.max(8.0) as u32)
        .and_then(|s| slint::Image::load_from_svg_data(s.as_bytes()).ok())
        .unwrap_or_default()
}

/// skyline.js `hash`: FNV-1a over the code points.
pub fn hash(text: &str) -> u32 {
    let mut x: u32 = 2166136261;
    for ch in text.chars() {
        x = (x ^ ch as u32).wrapping_mul(16777619);
    }
    x
}

/// skyline.js `randomFrom`: mulberry32.
pub fn random_from(seed: u32) -> impl FnMut() -> f64 {
    let mut a = seed as i32;
    move || {
        a = a.wrapping_add(0x6d2b79f5u32 as i32);
        let au = a as u32;
        let mut t = ((au ^ (au >> 15)) as i32).wrapping_mul(1 | a);
        let tu = t as u32;
        t = t.wrapping_add(((tu ^ (tu >> 7)) as i32).wrapping_mul(61 | t)) ^ t;
        let tu = t as u32;
        ((tu ^ (tu >> 14)) as f64) / 4294967296.0
    }
}

const GLYPH_SIZE: i32 = 5;

/// `glyphCells(id)`: the filled cells of the project's mark as (x, y); the same id always gives the same pattern.
pub fn glyph_cells(id: &str) -> Vec<(i32, i32)> {
    let mut random = random_from(hash(id));
    let middle = (GLYPH_SIZE + 1) / 2;
    let mut cells = Vec::new();
    for y in 0..GLYPH_SIZE {
        for x in 0..middle {
            if random() < 0.55 {
                cells.push((x, y));
                if x != GLYPH_SIZE - 1 - x {
                    cells.push((GLYPH_SIZE - 1 - x, y));
                }
            }
        }
    }
    if cells.len() >= GLYPH_SIZE as usize {
        cells
    } else {
        cells.extend([(2, 1), (2, 2), (2, 3), (1, 2), (3, 2)]);
        cells
    }
}

/// `glyph(id)` as SVG filled with `color`.
pub fn glyph_svg(id: &str, color: &str) -> String {
    let mut s = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"-1 -1 {0} {0}\" fill=\"{color}\">",
        GLYPH_SIZE + 2
    );
    for (x, y) in glyph_cells(id) {
        s.push_str(&format!(
            "<rect x=\"{x}\" y=\"{y}\" width=\"1\" height=\"1\"/>"
        ));
    }
    s.push_str("</svg>");
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sprite_has_every_icon_the_router_and_titlebar_use() {
        assert_eq!(names().len(), 89);
        for n in [
            "house", "box", "zap", "compass", "user", "settings", "trash-2", "minus", "x",
            "square", "copy",
        ] {
            assert!(has(n), "{n}");
        }
        for r in crate::routes::ROUTES {
            assert!(r.icon.is_none_or(has), "{}", r.id);
        }
    }

    #[test]
    fn svg_sizes_and_stroke() {
        let s = svg("house", 16, "#fff").unwrap();
        assert!(
            s.contains("width=\"16\"")
                && s.contains("stroke=\"#fff\"")
                && s.contains("stroke-width=\"2.25\"")
                && s.contains("<path")
        );
        assert!(svg("house", 99, "#fff").unwrap().contains("width=\"20\""));
        assert!(svg("nope", 20, "#fff").is_none());
        assert!(svg("x", 24, "red")
            .unwrap()
            .contains("stroke-width=\"1.5\""));
    }

    #[test]
    fn twelve_blocks_match_block_icons_js() {
        assert_eq!(block_keys().len(), 12);
        assert!(block_keys().iter().all(|k| tile(k, 32.0).is_some()));
        assert_eq!(&block_keys()[..3], &["workbench", "enchanter", "chest"]);
        let s = block_svg("grass", 24).unwrap();
        assert!(
            s.contains("width=\"24\"")
                && s.contains("crispEdges")
                && s.contains("fill=\"#62b53f\"")
        );
        assert!(block_svg("nope", 24).is_none());
        for (k, rects) in ART {
            assert!(!rects.is_empty(), "{k}");
            for (x, y, w, h, c) in *rects {
                assert!(
                    *x as u16 + *w as u16 <= 16 && *y as u16 + *h as u16 <= 16,
                    "{k} stays inside 16x16"
                );
                assert!(PALETTE.iter().any(|(p, _)| p == c), "{k} colour {c}");
            }
        }
    }

    // Values printed by node from the real skyline.js and glyph.js (U1 notes).
    #[test]
    fn hash_and_glyph_match_the_javascript() {
        assert_eq!(
            (hash("one"), hash("two"), hash("sodium"), hash("Ünï")),
            (3123124719, 3190065193, 539600902, 1951559808)
        );
        assert_eq!(
            glyph_cells("one"),
            [
                (0, 0),
                (4, 0),
                (1, 1),
                (3, 1),
                (1, 2),
                (3, 2),
                (0, 3),
                (4, 3),
                (2, 3),
                (0, 4),
                (4, 4),
                (1, 4),
                (3, 4)
            ]
        );
        assert_eq!(
            glyph_cells("sodium"),
            [(2, 0), (0, 1), (4, 1), (1, 2), (3, 2), (2, 3), (2, 4)]
        );
        assert_eq!(glyph_cells("Ünï"), [(1, 0), (3, 0), (2, 1), (2, 3), (2, 4)]);
        assert_ne!(glyph_cells("one"), glyph_cells("two"));
        assert!(glyph_cells("x").len() >= 5);
        assert!(glyph_svg("one", "#888").contains("viewBox=\"-1 -1 7 7\""));
    }

    #[test]
    fn the_sprite_is_the_icon_list_and_holds_every_icon_the_ui_names() {
        let root = format!("{}/../..", env!("CARGO_MANIFEST_DIR"));
        let list =
            std::fs::read_to_string(format!("{root}/crates/vx-ui/assets/web/icons.txt")).unwrap();
        let mut want: Vec<&str> = list
            .lines()
            .map(str::trim)
            .filter(|l| !l.is_empty() && !l.starts_with('#'))
            .collect();
        want.sort_unstable();
        let mut have = names();
        have.sort_unstable();
        assert_eq!(have, want);
        // every icon name written out in the native interface (XMCL draws its own glyph font, and this file is skipped)
        let mut dirs = vec![
            std::path::PathBuf::from(format!("{root}/crates/vx-ui/src")),
            std::path::PathBuf::from(format!("{root}/crates/vx-ui-base/src")),
            std::path::PathBuf::from(format!("{root}/crates/vx-ui-kit/src")),
            std::path::PathBuf::from(format!("{root}/crates/vx-ui-slint/ui")),
        ];
        let (mut used, mut missing) = (0, vec![]);
        while let Some(d) = dirs.pop() {
            for e in std::fs::read_dir(d).into_iter().flatten().flatten() {
                let p = e.path();
                if p.is_dir() {
                    dirs.push(p);
                } else if p.extension().is_some_and(|x| x == "rs" || x == "slint")
                    && !p.file_name().is_some_and(|n| {
                        let n = n.to_string_lossy();
                        n == "icons.rs" || n.starts_with("layout_xmcl")
                    })
                {
                    let text = std::fs::read_to_string(&p).unwrap();
                    for part in text.split("icon: \"").skip(1) {
                        let name = part.split('"').next().unwrap_or("");
                        let plain = !name.is_empty()
                            && name
                                .chars()
                                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-');
                        if plain {
                            used += 1;
                            if !has(name) {
                                missing.push(format!("{name} in {}", p.display()));
                            }
                        }
                    }
                }
            }
        }
        assert!(used > 0, "the scan is broken");
        assert!(missing.is_empty(), "{missing:#?}");
    }
}
