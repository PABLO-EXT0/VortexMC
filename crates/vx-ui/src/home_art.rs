//! The pictures behind Home's hero and news tiles. The software renderer rounds neither images nor gradients, so each
//! one is baked at the tile's own size: the scene cropped to cover, a dark scrim under the text, rounded corners.
//! The scenes were drawn by a script that now lives on branch `python-archive`.

use image::{imageops, RgbaImage};

/// The scrim's colour: the dark theme's page colour (the text on the pictures is white in every theme).
const SCRIM: [u8; 3] = [0x0c, 0x0f, 0x15];

/// A tile's scrim: (where from the top it starts, 0..1; how opaque it is at the bottom).
pub const HERO: (f32, f32) = (0.4, 0.92);
pub const NEWS: (f32, f32) = (0.0, 0.94);
/// How opaque the news scrim already is at its top.
const NEWS_TOP: f32 = 0.55;

fn scene(name: &str) -> &'static [u8] {
    macro_rules! jpg {
        ($f:literal) => {
            include_bytes!(concat!("../assets/home/", $f, ".jpg"))
        };
    }
    match name {
        "fabric" => jpg!("fabric"),
        "quilt" => jpg!("quilt"),
        "forge" => jpg!("forge"),
        "neoforge" => jpg!("neoforge"),
        "horizon" => jpg!("horizon"),
        "news" => jpg!("news"),
        _ => jpg!("vanilla"),
    }
}

/// Cuts the corners to `radius` pixels (the bottom pair only when `bottom`).
fn round(img: &mut RgbaImage, radius: f32, bottom: bool) {
    let (w, h) = img.dimensions();
    let r = radius.clamp(0.0, w.min(h) as f32 / 2.0);
    for (x, y, p) in img.enumerate_pixels_mut() {
        // distance past the corner circle's centre, in both directions
        let (fx, fy) = (x as f32 + 0.5, y as f32 + 0.5);
        let dx = (r - fx).max(fx - (w as f32 - r)).max(0.0);
        let low = if bottom { fy - (h as f32 - r) } else { 0.0 };
        let dy = (r - fy).max(low).max(0.0);
        if dx > 0.0 && dy > 0.0 {
            let cover = (r - dx.hypot(dy) + 0.5).clamp(0.0, 1.0);
            p.0[3] = (255.0 * cover) as u8;
        }
    }
}

/// An instance card's picture: the scene as it is, rounded at the top where the card is.
pub fn card(name: &str, w: u32, h: u32, radius: f32) -> Option<RgbaImage> {
    let mut img = bake(name, w, h, 0.0, (0.0, 0.0))?;
    round(&mut img, radius, false);
    Some(img)
}

/// The scene `name` at `w`x`h` pixels with `radius` pixel corners (straight RGBA).
pub fn bake(name: &str, w: u32, h: u32, radius: f32, scrim: (f32, f32)) -> Option<RgbaImage> {
    let src = image::load_from_memory(scene(name)).ok()?.to_rgba8();
    let (w, h) = (w.clamp(1, 4096), h.clamp(1, 4096));
    // cover: the largest part of the scene with the tile's shape, from its middle
    let k = (src.width() as f32 / w as f32).min(src.height() as f32 / h as f32);
    let (cw, ch) = (
        ((w as f32 * k) as u32).clamp(1, src.width()),
        ((h as f32 * k) as u32).clamp(1, src.height()),
    );
    let cut = imageops::crop_imm(
        &src,
        (src.width() - cw) / 2,
        (src.height() - ch) / 2,
        cw,
        ch,
    )
    .to_image();
    let mut out = imageops::resize(&cut, w, h, imageops::FilterType::Triangle);
    let top = if scrim == NEWS { NEWS_TOP } else { 0.0 };
    for (_, y, p) in out.enumerate_pixels_mut() {
        let t = y as f32 / (h.max(2) - 1) as f32;
        let a = top + (scrim.1 - top) * ((t - scrim.0) / (1.0 - scrim.0)).clamp(0.0, 1.0);
        for (c, s) in p.0.iter_mut().zip(SCRIM) {
            *c = (*c as f32 + (s as f32 - *c as f32) * a) as u8;
        }
    }
    round(&mut out, radius, true);
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn baked_tiles_have_round_corners_and_a_dark_foot() {
        for name in [
            "vanilla", "fabric", "quilt", "forge", "neoforge", "horizon", "news",
        ] {
            assert!(bake(name, 8, 8, 0.0, HERO).is_some(), "{name}");
        }
        let img = bake("fabric", 300, 200, 28.0, HERO).unwrap();
        assert_eq!(img.dimensions(), (300, 200));
        assert_eq!(img.get_pixel(0, 0).0[3], 0);
        assert_eq!(img.get_pixel(299, 199).0[3], 0);
        assert_eq!(img.get_pixel(150, 0).0[3], 255);
        assert_eq!(img.get_pixel(0, 100).0[3], 255);
        let foot = img.get_pixel(150, 199).0;
        assert!(foot[..3].iter().all(|c| *c < 40), "{foot:?}");
        let card = card("fabric", 300, 140, 14.0).unwrap();
        assert_eq!(card.get_pixel(0, 0).0[3], 0);
        assert_eq!(card.get_pixel(0, 139).0[3], 255);
        // a tall tile and an empty size still work
        assert_eq!(
            bake("news", 0, 900, 28.0, NEWS).unwrap().dimensions(),
            (1, 900)
        );
    }

    #[test]
    fn card_pictures_round_only_the_top_corners() {
        let img = card("fabric", 300, 148, 24.0).unwrap();
        let a = |x, y| img.get_pixel(x, y).0[3];
        assert_eq!((a(0, 0), a(299, 0)), (0, 0));
        assert_eq!((a(0, 147), a(299, 147)), (255, 255));
    }
}
