//! The head of a skin as a picture: the front face with the hat layer on top, nearest-neighbour scaled.
//! For the Accounts list (`head_pixels` is `Send`; `head_image` must run on the UI thread).
use crate::Texture;
use slint::{Image, Rgba8Pixel, SharedPixelBuffer};

/// Front face (8x8 at skin pixel (8, 8)) with the hat (40, 8) blended over it, scaled to `size` x `size`.
/// Skins of any size work: coordinates scale by `Texture::k`. Returns None for an empty texture.
pub fn head_pixels(skin: &Texture, size: u32) -> Option<SharedPixelBuffer<Rgba8Pixel>> {
    if skin.w < 64 * skin.k.max(1) || skin.h < 16 * skin.k.max(1) || size == 0 {
        return None;
    }
    let k = skin.k.max(1);
    let mut out = SharedPixelBuffer::<Rgba8Pixel>::new(size, size);
    let dst = out.make_mut_slice();
    let n = size as usize;
    for y in 0..n {
        for x in 0..n {
            // nearest neighbour: the head pixel under this output pixel
            let hx = x * 8 / n;
            let hy = y * 8 / n;
            let base = px(skin, (8 + hx) * k, (8 + hy) * k);
            let hat = px(skin, (40 + hx) * k, (8 + hy) * k);
            let c = blend(base, hat);
            dst[y * n + x] = Rgba8Pixel {
                r: c[0],
                g: c[1],
                b: c[2],
                a: 255,
            };
        }
    }
    Some(out)
}

/// The same picture as an `Image` (UI thread only).
pub fn head_image(skin: &Texture, size: u32) -> Option<Image> {
    head_pixels(skin, size).map(Image::from_rgba8)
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

/// The head of a screenshot-tour account, by its fixture name: Pablo has his own skin, the others get a catalogue skin.
/// None for a name without a fixture skin.
pub fn fixture_head_pixels(name: &str, size: u32) -> Option<SharedPixelBuffer<Rgba8Pixel>> {
    let texture = crate::fixtures::account_texture(name)?;
    head_pixels(&texture, size)
}

fn px(t: &Texture, x: usize, y: usize) -> [u8; 4] {
    let i = (y.min(t.h - 1) * t.w + x.min(t.w - 1)) * 4;
    [t.data[i], t.data[i + 1], t.data[i + 2], t.data[i + 3]]
}

/// Source-over of `top` on `base`, both straight alpha; the result is what the head looks like with the hat on.
fn blend(base: [u8; 4], top: [u8; 4]) -> [u8; 4] {
    let a = top[3] as u32;
    if a == 0 {
        return base;
    }
    let inv = 255 - a;
    let mut o = [0u8; 4];
    for c in 0..3 {
        o[c] = ((top[c] as u32 * a + base[c] as u32 * inv + 127) / 255) as u8;
    }
    o[3] = 255;
    o
}

#[cfg(test)]
mod tests {
    use super::*;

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
