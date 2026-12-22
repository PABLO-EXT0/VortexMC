//! Moves a picture by whole eighths of a pixel, right and down, so a slow float reads as smooth. The picture keeps its
//! size: a sharp four-sample filter along the moving axis, on premultiplied pixels. It is a little sharper than
//! Catmull-Rom, so the picture does not go soft between whole pixels.
use std::cell::RefCell;

use slint::{Image, Rgba8Pixel, SharedPixelBuffer};

/// Weights for a shift of 1 to 7 eighths, in 1/64ths. Each set sums to 64, and `2 * w0 + w1 - w3` is `8 * shift`.
const TAPS: [[i16; 4]; 7] = [
    [-1, 5, 65, -5],
    [-3, 15, 59, -7],
    [-6, 28, 50, -8],
    [-8, 40, 40, -8],
    [-8, 50, 28, -6],
    [-7, 59, 15, -3],
    [-5, 65, 5, -1],
];

thread_local! {
    /// Two pictures kept between calls: a shift down fills the first, a shift right the second.
    static SCRATCH: RefCell<[Vec<u8>; 2]> = const { RefCell::new([Vec::new(), Vec::new()]) };
}

/// The picture moved right and down by eighths of a pixel (0 to 7 each). Zero is the picture itself.
pub fn glide(picture: &Image, right: i32, down: i32) -> Image {
    let (right, down) = (right.clamp(0, 7) as usize, down.clamp(0, 7) as usize);
    if right == 0 && down == 0 {
        return picture.clone();
    }
    let Some(pixels) = picture.to_rgba8_premultiplied() else {
        return picture.clone();
    };
    let (w, h) = (pixels.width() as usize, pixels.height() as usize);
    let src = pixels.as_bytes();
    let out = SCRATCH.with_borrow_mut(|bufs| {
        let [a, b] = bufs;
        if down != 0 {
            shift_down(src, w * 4, h, down, a);
        }
        let done: &mut Vec<u8> = match (down != 0, right != 0) {
            (true, true) => {
                shift_right(a.as_slice(), w, h, right, b);
                b
            }
            (true, false) => a,
            _ => {
                shift_right(src, w, h, right, a);
                a
            }
        };
        fix_premultiplied(done);
        SharedPixelBuffer::<Rgba8Pixel>::clone_from_slice(done.as_slice(), w as u32, h as u32)
    });
    Image::from_rgba8_premultiplied(out)
}

/// Output row `y` takes source rows `y - 2 .. y + 1`; rows past the picture are transparent.
fn shift_down(src: &[u8], stride: usize, h: usize, by: usize, out: &mut Vec<u8>) {
    out.resize(stride * h, 0);
    let zero = vec![0u8; stride];
    let row = |y: isize| -> &[u8] {
        if y < 0 || y >= h as isize {
            &zero
        } else {
            &src[y as usize * stride..][..stride]
        }
    };
    // The rows with all four taps inside the picture, as one run.
    if h >= 3 {
        let n = (h - 3) * stride;
        mix_by(
            by,
            &mut out[2 * stride..2 * stride + n],
            [
                &src[..n],
                &src[stride..stride + n],
                &src[2 * stride..2 * stride + n],
                &src[3 * stride..3 * stride + n],
            ],
        );
    }
    let edge = (0..h).filter(|&y| y < 2 || y + 2 > h);
    for y in edge {
        let (y, dst) = (y as isize, y * stride);
        let taps = [row(y - 2), row(y - 1), row(y), row(y + 1)];
        mix_by(by, &mut out[dst..dst + stride], taps);
    }
}

/// Output pixel `x` takes source pixels `x - 2 .. x + 1` of its row; the edges are transparent.
fn shift_right(src: &[u8], w: usize, h: usize, by: usize, out: &mut Vec<u8>) {
    let stride = w * 4;
    out.resize(stride * h, 0);
    if w >= 3 {
        for (dst, s) in out.chunks_exact_mut(stride).zip(src.chunks_exact(stride)) {
            let n = (w - 3) * 4;
            mix_by(
                by,
                &mut dst[8..8 + n],
                [&s[0..n], &s[4..4 + n], &s[8..8 + n], &s[12..12 + n]],
            );
        }
    }
    for y in 0..h {
        for x in (0..w).filter(|&x| x < 2 || x + 2 > w) {
            let mut taps = [[0u8; 4]; 4];
            for (j, tap) in taps.iter_mut().enumerate() {
                let sx = (x + j).checked_sub(2);
                if let Some(sx) = sx.filter(|&sx| sx < w) {
                    let i = (y * w + sx) * 4;
                    tap.copy_from_slice(&src[i..i + 4]);
                }
            }
            let px = (y * w + x) * 4;
            out[px..px + 4].copy_from_slice(&one_pixel(by, taps));
        }
    }
}

/// One pixel of `mix`, for the picture's edges.
fn one_pixel(by: usize, taps: [[u8; 4]; 4]) -> [u8; 4] {
    let k = TAPS[by - 1];
    let mut out = [0u8; 4];
    for (c, o) in out.iter_mut().enumerate() {
        let s: i16 = k.iter().zip(taps).map(|(k, t)| k * i16::from(t[c])).sum();
        *o = ((s + 32) >> 6).clamp(0, 255) as u8;
    }
    out
}

/// `out = (k0*a + k1*b + k2*c + k3*d) / 64` for the weights of shift `N`, rounded and clamped to a byte. The sums fit
/// i16 (at most 80 * 255), so the multiplies stay in i16 and vectorise on plain SSE2.
fn mix<const N: usize>(out: &mut [u8], [a, b, c, d]: [&[u8]; 4]) {
    let [k0, k1, k2, k3] = TAPS[N - 1];
    let n = out.len();
    let (a, b, c, d) = (&a[..n], &b[..n], &c[..n], &d[..n]);
    for ((((o, &a), &b), &c), &d) in out.iter_mut().zip(a).zip(b).zip(c).zip(d) {
        let s = k0 * i16::from(a) + k1 * i16::from(b) + k2 * i16::from(c) + k3 * i16::from(d);
        *o = ((s + 32) >> 6).clamp(0, 255) as u8;
    }
}

/// `mix` for the shift `n` (1 to 7).
fn mix_by(n: usize, out: &mut [u8], src: [&[u8]; 4]) {
    match n {
        1 => mix::<1>(out, src),
        2 => mix::<2>(out, src),
        3 => mix::<3>(out, src),
        4 => mix::<4>(out, src),
        5 => mix::<5>(out, src),
        6 => mix::<6>(out, src),
        _ => mix::<7>(out, src),
    }
}

/// Bytes per `fix_premultiplied` step: small enough to stay in cache.
const CHUNK: usize = 256;

/// `0xff` on the bytes that are not colour lane `c` of a pixel, `0` on lane `c`.
const fn other_lanes(c: usize) -> [u8; CHUNK] {
    let mut a = [0u8; CHUNK];
    let mut i = 0;
    while i < CHUNK {
        if i % 4 != c {
            a[i] = 0xff;
        }
        i += 1;
    }
    a
}

const OTHER_LANES: [[u8; CHUNK]; 3] = [other_lanes(0), other_lanes(1), other_lanes(2)];

/// Keeps every colour at or below its alpha, as a premultiplied picture needs. Each colour lane is taken against the
/// alpha byte three bytes on, as a plain offset: no shuffles, so it vectorises.
fn fix_premultiplied(bytes: &mut [u8]) {
    for chunk in bytes.chunks_mut(CHUNK) {
        let m = chunk.len();
        let mut snap = [0u8; CHUNK + 3];
        snap[..m].copy_from_slice(chunk);
        for (c, others) in OTHER_LANES.iter().enumerate() {
            let alpha = &snap[3 - c..3 - c + m];
            for ((px, &a), &or) in chunk.iter_mut().zip(alpha).zip(&others[..m]) {
                *px = (*px).min(a | or);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const W: usize = 64;
    const H: usize = 128;

    fn blob() -> Vec<u8> {
        let mut bytes = vec![0u8; W * H * 4];
        for y in 0..H {
            let d = (y as f64 + 0.5) - 64.0;
            let a = (255.0 * (-d * d / (2.0 * 6.0 * 6.0)).exp()).round() as u8;
            for x in 0..W {
                let i = (y * W + x) * 4;
                bytes[i..i + 4].copy_from_slice(&[a, a, a, a]);
            }
        }
        bytes
    }

    fn pixels(bytes: &[u8]) -> SharedPixelBuffer<Rgba8Pixel> {
        SharedPixelBuffer::clone_from_slice(bytes, W as u32, H as u32)
    }

    fn down(src: &[u8], w: usize, h: usize, by: usize) -> Vec<u8> {
        let mut out = Vec::new();
        shift_down(src, w * 4, h, by, &mut out);
        out
    }

    fn right(src: &[u8], w: usize, h: usize, by: usize) -> Vec<u8> {
        let mut out = Vec::new();
        shift_right(src, w, h, by, &mut out);
        out
    }

    fn centre(bytes: &[u8]) -> f64 {
        let (mut sum, mut weighted) = (0.0, 0.0);
        for y in 0..H {
            let a: f64 = (0..W).map(|x| f64::from(bytes[(y * W + x) * 4 + 3])).sum();
            sum += a;
            weighted += a * (y as f64 + 0.5);
        }
        weighted / sum
    }

    #[test]
    fn weights_sum_to_64_and_keep_the_centre() {
        for (i, set) in TAPS.iter().enumerate() {
            let n = i as i16 + 1;
            assert_eq!(set.iter().sum::<i16>(), 64, "{set:?}");
            assert_eq!(2 * set[0] + set[1] - set[3], 8 * n, "{set:?}");
        }
    }

    #[test]
    fn zero_shift_is_unchanged() {
        let bytes = blob();
        let picture = Image::from_rgba8_premultiplied(pixels(&bytes));
        let same = glide(&picture, 0, 0);
        assert_eq!(
            same.to_rgba8_premultiplied().unwrap().as_bytes(),
            &bytes[..]
        );
    }

    #[test]
    fn flat_interior_stays_flat() {
        let (w, h) = (12, 12);
        let px = [200u8, 100, 50, 255];
        let bytes: Vec<u8> = px.iter().copied().cycle().take(w * h * 4).collect();
        for n in 1..8 {
            for out in [down(&bytes, w, h, n), right(&bytes, w, h, n)] {
                for y in 2..h - 2 {
                    for x in 2..w - 2 {
                        let i = (y * w + x) * 4;
                        assert_eq!(out[i..i + 4], px, "n={n} x={x} y={y}");
                    }
                }
            }
        }
    }

    #[test]
    fn centre_moves_by_the_shift() {
        let bytes = blob();
        let before = centre(&bytes);
        for n in 1..8 {
            let mut out = down(&bytes, W, H, n);
            fix_premultiplied(&mut out);
            let moved = centre(&out) - before;
            let want = n as f64 / 8.0;
            assert!((moved - want).abs() < 0.03, "n={n} moved={moved}");
        }
    }

    #[test]
    fn colour_never_exceeds_alpha() {
        let mut bytes = vec![0u8; W * H * 4];
        for (i, px) in bytes.as_chunks_mut::<4>().0.iter_mut().enumerate() {
            let a = if (i * 7) % 5 < 2 { 255 } else { (i % 40) as u8 };
            px.copy_from_slice(&[255, 255, 255, a]);
        }
        for (right_by, down_by) in [(3, 5), (7, 1), (0, 6), (4, 0)] {
            let mut out = bytes.clone();
            if down_by != 0 {
                out = down(&out, W, H, down_by);
            }
            if right_by != 0 {
                out = right(&out, W, H, right_by);
            }
            fix_premultiplied(&mut out);
            for px in out.as_chunks::<4>().0 {
                assert!(px[0].max(px[1]).max(px[2]) <= px[3]);
            }
        }
    }

    #[test]
    #[ignore]
    fn time_island_shift() {
        let (w, h) = (730u32, 700u32);
        let bytes: Vec<u8> = (0..w as usize * h as usize * 4)
            .map(|i| (i % 251) as u8)
            .collect();
        let picture =
            Image::from_rgba8_premultiplied(SharedPixelBuffer::clone_from_slice(&bytes, w, h));
        let runs = 20;
        for (name, right, down) in [("down", 0, 3), ("right", 5, 0), ("both", 5, 3)] {
            std::hint::black_box(glide(&picture, right, down));
            let t = std::time::Instant::now();
            for _ in 0..runs {
                std::hint::black_box(glide(&picture, right, down));
            }
            println!("730x700 {name}: {:?} per call", t.elapsed() / runs);
        }
    }
}
