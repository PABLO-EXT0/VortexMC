//! The skin as pictures: the head for the Accounts list, and the whole front-view figure for the catalogue cards.
//! Both are nearest-neighbour scaled and `Send`, so they can be built on a worker thread.
use crate::Texture;
use slint::{Rgba8Pixel, SharedPixelBuffer};

/// Output pixels per skin texel for the whole-figure picture (a 16x32 texel figure becomes 64x128).
pub const BODY_SCALE: usize = 4;

/// Front face (8x8 at skin pixel (8, 8)) with the hat (40, 8) blended over it, scaled to `size` x `size`.
/// Skins of any size work: coordinates scale by `Texture::k`. Returns None for an empty texture.
pub fn head_pixels(skin: &Texture, size: u32) -> Option<SharedPixelBuffer<Rgba8Pixel>> {
    let k = skin.k.max(1);
    if skin.w < 64 * k || skin.h < 16 * k || size == 0 {
        return None;
    }
    let hat = overlay_visible(skin, 40, 8, 8, 8);
    let n = size as usize;
    let mut bytes = Vec::with_capacity(n * n * 4);
    for i in 0..n * n {
        // nearest neighbour: the head texel under this output pixel
        let (hx, hy) = (i % n * 8 / n, i / n * 8 / n);
        let base = px(skin, (8 + hx) * k, (8 + hy) * k);
        let c = if hat {
            over(base, px(skin, (40 + hx) * k, (8 + hy) * k))
        } else {
            base
        };
        bytes.extend_from_slice(&[c[0], c[1], c[2], 255]);
    }
    Some(SharedPixelBuffer::clone_from_slice(&bytes, size, size))
}

/// The whole figure from the front, as a 16x32 texel picture scaled by `BODY_SCALE`.
/// Head (8x8), body (8x12), arms (4x12, or 3 wide for slim skins), legs (4x12 each), each with its second layer
/// (hat, jacket, sleeves, trousers) composited on top with alpha. Legacy 64x32 skins mirror the right limbs
/// for the left ones and have no second layer. Returns None when the texture is too small for a skin.
pub fn body_pixels(skin: &Texture) -> Option<SharedPixelBuffer<Rgba8Pixel>> {
    let k = skin.k.max(1);
    if skin.w < 64 * k || skin.h < 32 * k {
        return None;
    }
    let legacy = skin.h < 64 * k;
    let aw = if is_slim(skin) { 3 } else { 4 };
    // Left limbs: their own texels and a second layer on 64x64 skins; on legacy 64x32 skins mirrored right limbs.
    let (arm, leg, arm_layer, leg_layer) = if legacy {
        ((44, 20), (4, 20), None, None)
    } else {
        ((36, 52), (20, 52), Some((52, 52)), Some((4, 52)))
    };
    // Each part: base face, second layer, width, height, figure x and y, mirrored. The slim right arm sits one texel in.
    #[rustfmt::skip]
    let parts = [
        Part { base: (8, 8), layer: Some((40, 8)), w: 8, h: 8, dst: (4, 0), mirror: false },
        Part { base: (20, 20), layer: Some((20, 36)), w: 8, h: 12, dst: (4, 8), mirror: false },
        Part { base: (44, 20), layer: Some((44, 36)), w: aw, h: 12, dst: (4 - aw, 8), mirror: false },
        Part { base: (4, 20), layer: Some((4, 36)), w: 4, h: 12, dst: (4, 20), mirror: false },
        Part { base: arm, layer: arm_layer, w: aw, h: 12, dst: (12, 8), mirror: legacy },
        Part { base: leg, layer: leg_layer, w: 4, h: 12, dst: (8, 20), mirror: legacy },
    ];
    let mut canvas = [[0u8; 4]; 16 * 32];
    for p in &parts {
        draw_part(skin, &mut canvas, p);
    }
    let s = BODY_SCALE;
    let (w, h) = (16 * s, 32 * s);
    let bytes: Vec<u8> = (0..w * h)
        .flat_map(|j| canvas[j / w / s * 16 + j % w / s])
        .collect();
    Some(SharedPixelBuffer::clone_from_slice(
        &bytes, w as u32, h as u32,
    ))
}

/// One limb or the head in the front view, in skin texels (`base`, `layer`) and figure texels (`dst`).
#[derive(Clone, Copy)]
struct Part {
    base: (usize, usize),
    layer: Option<(usize, usize)>,
    w: usize,
    h: usize,
    dst: (usize, usize),
    mirror: bool,
}

/// Paints one part of the figure: its base face, then its second layer where that layer is drawn.
fn draw_part(skin: &Texture, canvas: &mut [[u8; 4]; 16 * 32], p: &Part) {
    let k = skin.k.max(1);
    let layer = p
        .layer
        .filter(|&(x, y)| overlay_visible(skin, x, y, p.w, p.h));
    for r in 0..p.h {
        for c in 0..p.w {
            let sc = if p.mirror { p.w - 1 - c } else { c };
            let i = (p.dst.1 + r) * 16 + p.dst.0 + c;
            canvas[i] = over(canvas[i], px(skin, (p.base.0 + sc) * k, (p.base.1 + r) * k));
            if let Some((x, y)) = layer {
                canvas[i] = over(canvas[i], px(skin, (x + sc) * k, (y + r) * k));
            }
        }
    }
}

/// Whether a second layer region (skin texels) is drawn: only where alpha is above zero, never on legacy 64x32
/// skins, and not where the region is one opaque colour (an unused block filled with black).
fn overlay_visible(t: &Texture, x: usize, y: usize, w: usize, h: usize) -> bool {
    let k = t.k.max(1);
    if t.h < 64 * k {
        return false;
    }
    let first = px(t, x * k, y * k);
    (0..h * k).any(|ry| {
        (0..w * k).any(|rx| {
            let p = px(t, x * k + rx, y * k + ry);
            p[3] != 255 || p[..3] != first[..3]
        })
    })
}

/// Slim arms leave the fourth column of their faces clear (checked on both arms of a 64x64 skin).
fn is_slim(t: &Texture) -> bool {
    let k = t.k.max(1);
    let clear = |x: usize, y0: usize, y1: usize| (y0..y1).all(|y| px(t, x * k, y * k)[3] == 0);
    let right = clear(47, 20, 32) && clear(47, 36, 48);
    right && (t.h < 64 * k || (clear(39, 52, 64) && clear(55, 52, 64)))
}

/// The head of a screenshot-tour account, by its fixture name: Pablo has his own skin, the others get a catalogue skin.
/// None for a name without a fixture skin.
pub fn fixture_head_pixels(name: &str, size: u32) -> Option<SharedPixelBuffer<Rgba8Pixel>> {
    let texture = crate::fixtures::account_texture(name)?;
    head_pixels(&texture, size)
}

/// Screenshot tour only: the whole front-view figure of a fixture account (by name), or None without a fixture skin.
pub fn fixture_figure_pixels(name: &str) -> Option<SharedPixelBuffer<Rgba8Pixel>> {
    let texture = crate::fixtures::account_texture(name)?;
    body_pixels(&texture)
}

/// The front of a cape (10x16 texels at (1, 1) on a 64x32 cape sheet), scaled by 8 with nearest neighbour.
/// None when the texture is too small to be a cape.
pub fn cape_front_pixels(cape: &Texture) -> Option<SharedPixelBuffer<Rgba8Pixel>> {
    let k = cape.k.max(1);
    if cape.w < 64 * k || cape.h < 32 * k {
        return None;
    }
    const SCALE: usize = 8;
    let (w, h) = (10 * SCALE, 16 * SCALE);
    let mut bytes = Vec::with_capacity(w * h * 4);
    for y in 0..h {
        for x in 0..w {
            let c = px(cape, (1 + x / SCALE) * k, (1 + y / SCALE) * k);
            bytes.extend_from_slice(&c);
        }
    }
    Some(SharedPixelBuffer::clone_from_slice(
        &bytes, w as u32, h as u32,
    ))
}

/// The face for an account with no skin: a plain 8x8 head (hair, eyes, mouth), scaled to `size` x `size`.
pub fn default_face_pixels(size: u32) -> SharedPixelBuffer<Rgba8Pixel> {
    const GRID: [&str; 8] = [
        "HHHHHHHH", "HHHHHHHH", "HSSSSSSH", "SEESSEES", "SSSSSSSS", "SSSMMSSS", "SSSSSSSS",
        "SSSSSSSS",
    ];
    let mut out = SharedPixelBuffer::<Rgba8Pixel>::new(size.max(1), size.max(1));
    let n = size.max(1) as usize;
    let dst = out.make_mut_slice();
    for y in 0..n {
        for x in 0..n {
            let cell = GRID[y * 8 / n].as_bytes()[x * 8 / n];
            let [r, g, b] = match cell {
                b'H' => [0x3B, 0x2A, 0x1E],
                b'E' => [0x2B, 0x2B, 0x33],
                b'M' => [0x7A, 0x4B, 0x3A],
                _ => [0xC9, 0x8F, 0x6B],
            };
            dst[y * n + x] = Rgba8Pixel { r, g, b, a: 255 };
        }
    }
    out
}

fn px(t: &Texture, x: usize, y: usize) -> [u8; 4] {
    let i = (y.min(t.h - 1) * t.w + x.min(t.w - 1)) * 4;
    [t.data[i], t.data[i + 1], t.data[i + 2], t.data[i + 3]]
}

/// Source-over of straight-alpha `top` on `base`, keeping partial alpha. Integer maths, no drift across layers.
fn over(base: [u8; 4], top: [u8; 4]) -> [u8; 4] {
    let at = top[3] as u32;
    if at == 0 {
        return base;
    }
    let ab = base[3] as u32;
    let ao = at * 255 + ab * (255 - at);
    if ao == 0 {
        return [0; 4];
    }
    let mut o = [0u8; 4];
    for c in 0..3 {
        let num = top[c] as u32 * at * 255 + base[c] as u32 * ab * (255 - at);
        o[c] = ((num + ao / 2) / ao) as u8;
    }
    o[3] = ((ao + 127) / 255) as u8;
    o
}

#[cfg(test)]
mod tests {
    use super::*;

    const RED: [u8; 4] = [200, 0, 0, 255];
    const BLUE: [u8; 4] = [0, 0, 200, 255];
    const GREEN: [u8; 4] = [0, 200, 0, 255];
    const BLACK: [u8; 4] = [0, 0, 0, 255];

    /// A `w` x `h` skin, clear except for the `(x, y, w, h, colour)` rectangles.
    fn skin(w: usize, h: usize, rects: &[(usize, usize, usize, usize, [u8; 4])]) -> Texture {
        let mut t = Texture::from_rgba(vec![0; w * h * 4], w, h);
        for &(x0, y0, rw, rh, c) in rects {
            for (x, y) in (x0..x0 + rw).flat_map(|x| (y0..y0 + rh).map(move |y| (x, y))) {
                t.data[(y * w + x) * 4..][..4].copy_from_slice(&c);
            }
        }
        t
    }

    /// Pixel (x, y) of a picture, as [r, g, b, a].
    fn at(img: &SharedPixelBuffer<Rgba8Pixel>, x: usize, y: usize) -> [u8; 4] {
        let p = img.as_slice()[y * img.width() as usize + x];
        [p.r, p.g, p.b, p.a]
    }

    /// Pixel of the figure at texel (x, y).
    fn texel(img: &SharedPixelBuffer<Rgba8Pixel>, x: usize, y: usize) -> [u8; 4] {
        at(img, x * BODY_SCALE, y * BODY_SCALE)
    }

    #[test]
    fn hats_never_paint_the_face_black() {
        // a clear hat keeps the face; an opaque black block is ignored on legacy 64x32 and on a uniform 64x64
        let face = (8, 8, 8, 8, RED);
        let black = (40, 8, 8, 8, BLACK);
        let clear = skin(64, 64, &[face]);
        assert_eq!(at(&head_pixels(&clear, 8).unwrap(), 7, 7), RED);
        for h in [32, 64] {
            let t = skin(64, h, &[face, black]);
            assert_eq!(at(&head_pixels(&t, 8).unwrap(), 0, 0), RED, "height {h}");
            assert_eq!(texel(&body_pixels(&t).unwrap(), 4, 0), RED, "height {h}");
        }
        // one opaque white hat texel is drawn: the region is not uniform
        let t = skin(64, 64, &[face, (40, 8, 1, 1, [255; 4])]);
        assert_eq!(at(&head_pixels(&t, 8).unwrap(), 0, 0), [255; 4]);
    }

    #[test]
    fn the_figure_has_each_part_in_place_mirrored_legacy_and_slim_arms() {
        #[rustfmt::skip]
        let t = skin(64, 64, &[
            (8, 8, 8, 8, RED), (20, 20, 8, 12, BLUE),
            (44, 20, 3, 12, GREEN), // slim right arm: the fourth column stays clear
            (4, 20, 4, 12, RED), (20, 52, 4, 12, BLUE),
        ]);
        let img = body_pixels(&t).unwrap();
        assert_eq!((img.width(), img.height()), (64, 128));
        assert_eq!(texel(&img, 8, 2), RED); // head
        assert_eq!(texel(&img, 6, 10), BLUE); // body
        assert_eq!(texel(&img, 1, 10), GREEN); // slim right arm, viewer's left
        assert_eq!(texel(&img, 0, 10)[3], 0); // its outer texel is clear
        assert_eq!(texel(&img, 5, 25), RED); // right leg
        assert_eq!(texel(&img, 10, 25), BLUE); // left leg
                                               // legacy 64x32: the left arm is the right arm mirrored, and the hat block is ignored
        #[rustfmt::skip]
        let t = skin(64, 32, &[(44, 20, 1, 12, RED), (47, 20, 1, 12, GREEN), (40, 8, 8, 8, [255; 4])]);
        let img = body_pixels(&t).unwrap();
        assert_eq!(texel(&img, 15, 10), RED);
        assert_eq!(texel(&img, 12, 10), GREEN);
        assert_eq!(texel(&img, 4, 0)[3], 0); // no hat on legacy
        assert!(body_pixels(&skin(64, 16, &[])).is_none());
    }

    #[test]
    fn head_is_a_square_of_the_requested_size_with_the_hat_on_top() {
        let mut data = vec![0u8; 64 * 64 * 4];
        for i in 0..64 * 64 {
            data[i * 4..i * 4 + 4].copy_from_slice(&[10, 20, 30, 255]); // base
        }
        // hat pixel at (40, 8) is red and fully opaque: the output pixel at the top-left maps there
        let i = (8 * 64 + 40) * 4;
        data[i..i + 4].copy_from_slice(&[200, 0, 0, 255]);
        let t = Texture::from_rgba(data, 64, 64);
        let img = head_pixels(&t, 64).unwrap();
        assert_eq!((img.width(), img.height()), (64, 64));
        let p = img.as_slice()[0];
        assert_eq!((p.r, p.g, p.b), (200, 0, 0));
        let q = img.as_slice()[63 * 64 + 63];
        assert_eq!((q.r, q.g, q.b), (10, 20, 30));
    }

    #[test]
    fn a_texture_too_small_for_a_head_gives_nothing() {
        let t = Texture::from_rgba(vec![0; 16 * 16 * 4], 16, 16);
        assert!(head_pixels(&t, 32).is_none());
    }

    #[test]
    fn default_face_is_square_and_has_eyes_and_hair() {
        let img = default_face_pixels(16);
        assert_eq!((img.width(), img.height()), (16, 16));
        let px = |x: usize, y: usize| img.as_slice()[y * 16 + x];
        assert_eq!((px(0, 0).r, px(0, 0).g), (0x3B, 0x2A)); // hair at the top
        assert_eq!((px(4, 6).r, px(4, 6).g), (0x2B, 0x2B)); // eye
    }

    #[test]
    fn tour_accounts_get_a_fixture_head_and_names_are_stable() {
        let pablo = fixture_head_pixels("Pablo", 32).expect("Pablo has a skin");
        assert_eq!((pablo.width(), pablo.height()), (32, 32));
        assert!(fixture_head_pixels("", 32).is_none());
        let a = fixture_head_pixels("Mika", 32).map(|b| b.as_slice().to_vec());
        let b = fixture_head_pixels("Mika", 32).map(|b| b.as_slice().to_vec());
        assert_eq!(a, b);
    }
}
