//! Turns blocks into an isometric picture, and fits pictures to the exact size they are drawn at.
use crate::textures::{texture, Texture};
use crate::voxels::{Block, World};
use crate::{mix, Rgba};
use std::collections::HashMap;

/// Block, top face, side face, and whether it glows (glowing faces take no shadow).
pub(crate) const BLOCKS: [(&str, &str, &str, bool); 39] = [
    ("grass", "grassTop", "grassSide", false),
    ("dirt", "dirt", "dirt", false),
    ("stone", "stone", "stone", false),
    ("deep", "deep", "deep", false),
    ("cobble", "cobble", "cobble", false),
    ("sand", "sand", "sand", false),
    ("snow", "snow", "snowSide", false),
    ("snowb", "snow", "snow", false),
    ("ice", "ice", "ice", false),
    ("water", "water", "water", true),
    ("lava", "lava", "lava", true),
    ("log", "logTop", "log", false),
    ("palm", "logTop", "palm", false),
    ("leaf", "leaf", "leaf", false),
    ("pine", "pine", "pine", false),
    ("jungle", "jungle", "jungle", false),
    ("blossom", "blossom", "blossom", false),
    ("cleaf", "crimsonLeaf", "crimsonLeaf", false),
    ("autumn", "autumn", "autumn", false),
    ("plank", "plank", "plank", false),
    ("dark", "dark", "dark", false),
    ("roof", "roof", "roof", false),
    ("blue", "blue", "blue", false),
    ("white", "white", "white", false),
    ("window", "plank", "window", true),
    ("portal", "portal", "portal", true),
    ("path", "path", "dirt", false),
    ("farm", "farm", "dirt", false),
    ("redLamp", "redLamp", "redLamp", true),
    ("amethyst", "amethyst", "amethyst", true),
    ("brick", "brick", "brick", false),
    ("diamond", "diamond", "diamond", false),
    ("magma", "magma", "magma", true),
    ("lamp", "lamp", "lamp", true),
    ("obsidian", "obsidian", "obsidian", false),
    ("nether", "netherrack", "netherrack", false),
    ("crimson", "crimson", "netherrack", false),
    ("shelf", "plank", "shelf", false),
    ("end", "end", "end", false),
];

/// Blocks whose three faces share one texture of the same name.
const PLAIN: [&str; 7] = [
    "iron", "copper", "coal", "gold", "emerald", "redOre", "moss",
];

/// Thin things that stand on a block: stem and head colours.
fn post(block: Block) -> Option<(u32, u32)> {
    Some(match block {
        "torch" => (0x6d5130, 0xffd95c),
        "poppy" => (0x4f9a3a, 0xe8483c),
        "daisy" => (0x4f9a3a, 0xffffff),
        "tulip" => (0x4f9a3a, 0xff9ecb),
        "wheat" => (0xc79a35, 0xf0cf62),
        "reed" => (0x5fae4a, 0x8fd26a),
        "bell" => (0x4f9a3a, 0x7da4ff),
        "lantern" => (0x444444, 0xffc95c),
        "wire" => (0xc4241a, 0xff4635),
        "crystal" => (0x9365d6, 0xe3c2ff),
        _ => return None,
    })
}

/// A finished picture and how to find a block's top on it.
#[derive(Clone, Debug)]
pub struct Island {
    pub picture: Rgba,
    /// Height divided by width.
    pub ratio: f32,
    origin: (f64, f64),
    block: f64,
    mirror: bool,
}

impl Island {
    /// The middle of the top of the block at `(x, y, 0)`, as a fraction of the picture's width and height.
    pub fn spot(&self, (x, y): (i32, i32)) -> (f32, f32) {
        let (x, y) = if self.mirror { (y, x) } else { (x, y) };
        let (a, b) = (self.block * COS, self.block * 0.5);
        let px = self.origin.0 + f64::from(x - y) * a;
        let py = self.origin.1 + f64::from(x + y) * b + b;
        (
            (px / f64::from(self.picture.width)) as f32,
            (py / f64::from(self.picture.height)) as f32,
        )
    }
}

const COS: f64 = 0.866;
/// Shadow colour on side faces and under trees.
const SHADOW: [u8; 3] = [14, 10, 40];

/// A parallelogram on the canvas: where it starts and its two edges.
struct Face {
    at: (f64, f64),
    u: (f64, f64),
    v: (f64, f64),
}

struct Canvas {
    out: Rgba,
}

impl Canvas {
    fn put(&mut self, x: i64, y: i64, c: [u8; 3]) {
        let (w, h) = (i64::from(self.out.width), i64::from(self.out.height));
        if x >= 0 && y >= 0 && x < w && y < h {
            let i = ((y * w + x) * 4) as usize;
            self.out.data[i..i + 4].copy_from_slice(&[c[0], c[1], c[2], 255]);
        }
    }

    fn rect(&mut self, x: f64, y: f64, w: f64, h: f64, color: u32) {
        let c = crate::shade(color, 1.0);
        for py in y.round() as i64..(y + h).round() as i64 {
            for px in x.round() as i64..(x + w).round() as i64 {
                self.put(px, py, c);
            }
        }
    }

    /// Paints a 16x16 texture over the face, slightly past its edges so neighbours leave no seam.
    fn face(&mut self, tex: &Texture, f: &Face) {
        let det = f.u.0 * f.v.1 - f.u.1 * f.v.0;
        let (xs, ys) = (
            [0.0, f.u.0, f.v.0, f.u.0 + f.v.0],
            [0.0, f.u.1, f.v.1, f.u.1 + f.v.1],
        );
        let low = |v: [f64; 4]| v.into_iter().fold(f64::MAX, f64::min);
        let high = |v: [f64; 4]| v.into_iter().fold(f64::MIN, f64::max);
        const PAST: f64 = 0.012;
        for py in (f.at.1 + low(ys)).floor() as i64..=(f.at.1 + high(ys)).ceil() as i64 {
            for px in (f.at.0 + low(xs)).floor() as i64..=(f.at.0 + high(xs)).ceil() as i64 {
                let (dx, dy) = (px as f64 + 0.5 - f.at.0, py as f64 + 0.5 - f.at.1);
                let u = (dx * f.v.1 - dy * f.v.0) / det;
                let v = (dy * f.u.0 - dx * f.u.1) / det;
                if u < -PAST || v < -PAST || u > 1.0 + PAST || v > 1.0 + PAST {
                    continue;
                }
                let tu = ((u * 16.0).max(0.0) as usize).min(15);
                let tv = ((v * 16.0).max(0.0) as usize).min(15);
                self.put(px, py, tex[tv * 16 + tu]);
            }
        }
    }
}

/// Textures by name and darkness, so each is made and shaded once.
#[derive(Default)]
struct Textures {
    plain: HashMap<&'static str, Texture>,
    shaded: HashMap<(&'static str, u32), Texture>,
}

impl Textures {
    fn get(&mut self, name: &'static str, dark: f64) -> &Texture {
        let key = (name, (dark * 1000.0) as u32);
        if !self.shaded.contains_key(&key) {
            let plain = self.plain.entry(name).or_insert_with(|| texture(name));
            let shaded = plain.map(|c| mix(c, SHADOW, dark));
            self.shaded.insert(key, shaded);
        }
        &self.shaded[&key]
    }
}

fn faces(block: Block) -> (&'static str, &'static str, bool) {
    if let Some(name) = PLAIN.iter().find(|p| **p == block) {
        return (name, name, false);
    }
    BLOCKS
        .iter()
        .find(|b| b.0 == block)
        .map_or(("stone", "stone", false), |b| (b.1, b.2, b.3))
}

/// Draws `world` with blocks `size` pixels tall.
pub fn draw(world: &World, size: f64, mirror: bool) -> Island {
    draw_rows(world, size, mirror, None)
}

/// `draw`, or only the blocks at height `row` as they look before anything above them exists.
fn draw_rows(world: &World, size: f64, mirror: bool, row: Option<i32>) -> Island {
    let (a, b, s) = (size * COS, size * 0.5, size);
    let blocks = world.blocks();
    let mut list: Vec<_> = blocks.iter().map(|(p, n)| (*p, *n)).collect();
    list.sort_unstable_by_key(|((x, y, z), _)| (x + y + z, *z, *x));
    let mut edge = (f64::MAX, f64::MIN, f64::MAX, f64::MIN);
    for ((x, y, z), _) in &list {
        let px = f64::from(x - y) * a;
        let py = f64::from(x + y) * b - f64::from(*z) * s;
        edge = (
            edge.0.min(px - a),
            edge.1.max(px + a),
            edge.2.min(py - s),
            edge.3.max(py + s),
        );
    }
    let (width, height) = (
        (edge.1 - edge.0).ceil() as u32 + 4,
        (edge.3 - edge.2).ceil() as u32 + 4,
    );
    let (ox, oy) = (2.0 - edge.0, 2.0 - edge.2);
    let mut canvas = Canvas {
        out: Rgba {
            data: vec![0; (width * height * 4) as usize],
            width,
            height,
        },
    };
    let solid = |x: i32, y: i32, z: i32| {
        row.is_none_or(|top| z <= top) && blocks.get(&(x, y, z)).is_some_and(|n| post(n).is_none())
    };
    let mut textures = Textures::default();
    for ((x, y, z), name) in list {
        if row.is_some_and(|only| only != z) {
            continue;
        }
        let px = ox + f64::from(x - y) * a;
        let py = oy + f64::from(x + y) * b - f64::from(z) * s - s;
        if let Some(colors) = post(name) {
            thin(&mut canvas, name, colors, (px, py + s), s);
            continue;
        }
        let (top, side, glow) = faces(name);
        if !solid(x, y, z + 1) {
            let shaded =
                (1..9).any(|k| solid(x - k, y, z + k) || k > 1 && solid(x - k, y, z + k + 1));
            let dark = if shaded && !glow { 0.3 } else { 0.0 };
            canvas.face(
                textures.get(top, dark),
                &Face {
                    at: (px, py),
                    u: (a, b),
                    v: (-a, b),
                },
            );
        }
        let depth = f64::from((-z).max(0)) * 0.035;
        if !solid(x, y + 1, z) {
            let dark = if glow { 0.05 } else { 0.2 } + depth.min(0.28);
            canvas.face(
                textures.get(side, dark),
                &Face {
                    at: (px - a, py + b),
                    u: (a, b),
                    v: (0.0, s),
                },
            );
        }
        if !solid(x + 1, y, z) {
            let dark = if glow { 0.16 } else { 0.42 } + depth.min(0.24);
            canvas.face(
                textures.get(side, dark),
                &Face {
                    at: (px, py + 2.0 * b),
                    u: (a, -b),
                    v: (0.0, s),
                },
            );
        }
    }
    Island {
        ratio: height as f32 / width as f32,
        picture: canvas.out,
        origin: (ox, oy),
        block: size,
        mirror,
    }
}

/// Flowers, torches, wheat and wires. `at` is the back corner of the ground they stand on.
fn thin(canvas: &mut Canvas, name: Block, (stem, head): (u32, u32), at: (f64, f64), s: f64) {
    let (a, b) = (s * COS, s * 0.5);
    if name == "wire" {
        for (from, wide, long) in [((6.0, 0.0), 4.0, 16.0), ((0.0, 6.0), 16.0, 4.0)] {
            let spot = (
                at.0 + (from.0 - from.1) * a / 16.0,
                at.1 + (from.0 + from.1) * b / 16.0,
            );
            let color = [[255, 70, 53]; 256];
            let u = (a * wide / 16.0, b * wide / 16.0);
            let v = (-a * long / 16.0, b * long / 16.0);
            canvas.face(&color, &Face { at: spot, u, v });
        }
        return;
    }
    let (cx, cy) = (at.0, at.1 + b);
    if name == "wheat" || name == "reed" {
        for i in [-0.2, 0.0, 0.2] {
            canvas.rect(cx + i * s, cy - s * 0.6, s * 0.1, s * 0.6, stem);
            canvas.rect(
                cx + i * s - s * 0.02,
                cy - s * 0.85,
                s * 0.14,
                s * 0.36,
                head,
            );
        }
        return;
    }
    canvas.rect(cx - s * 0.06, cy - s * 0.62, s * 0.13, s * 0.62, stem);
    canvas.rect(cx - s * 0.16, cy - s * 0.8, s * 0.32, s * 0.28, head);
}

/// Block size for a picture `width` wide: about two drawn pixels per final one; small pictures get more, which keeps
/// them clean.
fn build_size(world: &World, width: u32) -> f64 {
    let span = if world.radius > 4 { 26.0 } else { 16.0 };
    (f64::from(width.max(48)) * 2.0 / span).clamp(10.0, 72.0)
}

/// The island `name` as a picture `width` pixels wide, drawn larger first and then averaged down.
pub fn island(name: &str, variant: u32, width: u32) -> Island {
    let world = crate::islands::build(name, variant);
    let mirror = variant % 2 == 1;
    let mut out = draw(&world, build_size(&world, width), mirror);
    let scale = f64::from(width.max(1)) / f64::from(out.picture.width);
    let height = (f64::from(out.picture.height) * scale).round().max(1.0) as u32;
    let full = (f64::from(out.picture.width), f64::from(out.picture.height));
    out.picture = fit(&out.picture, width.max(1), height);
    out.origin = (
        out.origin.0 * f64::from(width) / full.0,
        out.origin.1 * f64::from(height) / full.1,
    );
    out.block *= scale;
    out
}

/// Area-averages `src` down (or up) to `width` x `height`.
pub fn fit(src: &Rgba, width: u32, height: u32) -> Rgba {
    let (sw, sh) = (src.width as usize, src.height as usize);
    let (dw, dh) = (width as usize, height as usize);
    let columns = spans(sw, dw);
    let rows = spans(sh, dh);
    // Across first, premultiplied; then down.
    let mut wide = vec![0f32; dw * sh * 4];
    for y in 0..sh {
        for (x, (from, weights)) in columns.iter().enumerate() {
            let mut sum = [0f32; 4];
            for (k, w) in weights.iter().enumerate() {
                let i = (y * sw + from + k) * 4;
                let alpha = f32::from(src.data[i + 3]) / 255.0 * w;
                if alpha > 0.0 {
                    for c in 0..3 {
                        sum[c] += f32::from(src.data[i + c]) * alpha;
                    }
                    sum[3] += alpha;
                }
            }
            wide[(y * dw + x) * 4..][..4].copy_from_slice(&sum);
        }
    }
    let mut data = vec![0u8; dw * dh * 4];
    let mut line = vec![0f32; dw * 4];
    for (y, (from, weights)) in rows.iter().enumerate() {
        line.fill(0.0);
        for (k, w) in weights.iter().enumerate() {
            for (sum, v) in line.iter_mut().zip(&wide[(from + k) * dw * 4..][..dw * 4]) {
                *sum += v * w;
            }
        }
        for (out, px) in data[y * dw * 4..][..dw * 4]
            .as_chunks_mut::<4>()
            .0
            .iter_mut()
            .zip(line.as_chunks::<4>().0.iter())
        {
            if px[3] > 0.002 {
                for c in 0..3 {
                    out[c] = (px[c] / px[3]).round().clamp(0.0, 255.0) as u8;
                }
                out[3] = (px[3] * 255.0).round().clamp(0.0, 255.0) as u8;
            }
        }
    }
    Rgba {
        data,
        width,
        height,
    }
}

/// For every output pixel: the first source pixel under it and the share of each one it covers.
fn spans(from: usize, to: usize) -> Vec<(usize, Vec<f32>)> {
    let step = from as f64 / to as f64;
    (0..to)
        .map(|i| {
            let (a, b) = (i as f64 * step, (i + 1) as f64 * step);
            let first = (a as usize).min(from - 1);
            let last = (b.ceil() as usize).clamp(first + 1, from);
            let weights = (first..last)
                .map(|p| (((p + 1) as f64).min(b) - (p as f64).max(a)).max(0.0) / step)
                .map(|w| w as f32)
                .collect();
            (first, weights)
        })
        .collect()
}

/// An island cut into its rows of blocks, bottom row first, each as large as the whole picture. Shown one after the
/// other they build the island up.
pub fn layers(name: &str, variant: u32, width: u32) -> Vec<Rgba> {
    let world = crate::islands::build(name, variant);
    let whole = island(name, variant, width).picture;
    world
        .levels()
        .into_iter()
        .map(|z| {
            let row = draw_rows(&world, build_size(&world, width), variant % 2 == 1, Some(z));
            fit(&row.picture, whole.width, whole.height)
        })
        .collect()
}

/// Part of an island and where it goes on the whole picture.
#[derive(Clone, Debug)]
pub struct Band {
    pub picture: Rgba,
    pub x: u32,
    pub y: u32,
}

/// An island in at most `count` slices, bottom first, each cut to the pixels it has. Laid down one after the other they
/// build the island.
pub fn bands(name: &str, variant: u32, width: u32, count: usize) -> Vec<Band> {
    let rows = layers(name, variant, width);
    let each = rows.len().div_ceil(count.max(1)).max(1);
    rows.chunks(each)
        .map(|rows| {
            let mut sum = rows[0].clone();
            for row in &rows[1..] {
                lay(&mut sum, row);
            }
            trim(&sum)
        })
        .collect()
}

/// Where a broken island is torn, from top to bottom: height and place, as parts of the picture.
const TEAR: [(f32, f32); 7] = [
    (0.0, 0.54),
    (0.22, 0.47),
    (0.38, 0.56),
    (0.58, 0.46),
    (0.78, 0.53),
    (0.9, 0.5),
    (1.0, 0.47),
];

/// Leaves only the left or right half of a torn island. The edge follows blocky steps, like everything else here.
pub fn tear(picture: &mut Rgba, left: bool) {
    let (width, height) = (picture.width as usize, picture.height as usize);
    let step = (height / 90).max(1);
    for (y, row) in picture.data.chunks_exact_mut(width * 4).enumerate() {
        let at = (y / step * step) as f32 / height as f32;
        let i = TEAR.iter().rposition(|p| p.0 <= at).unwrap_or(0);
        let (from, to) = (TEAR[i], TEAR[(i + 1).min(TEAR.len() - 1)]);
        let part = if to.0 > from.0 {
            (at - from.0) / (to.0 - from.0)
        } else {
            0.0
        };
        let edge = ((from.1 + (to.1 - from.1) * part) * width as f32) as usize / step * step;
        let gone = if left {
            edge * 4..width * 4
        } else {
            0..edge * 4
        };
        row[gone].fill(0);
    }
}

fn lay(under: &mut Rgba, over: &Rgba) {
    for (a, b) in under
        .data
        .as_chunks_mut::<4>()
        .0
        .iter_mut()
        .zip(over.data.as_chunks::<4>().0.iter())
    {
        match b[3] {
            0 => {}
            255 => a.copy_from_slice(b),
            _ => {
                let (top, low) = (f32::from(b[3]) / 255.0, f32::from(a[3]) / 255.0);
                let alpha = top + low * (1.0 - top);
                for c in 0..3 {
                    let mixed = f32::from(b[c]) * top + f32::from(a[c]) * low * (1.0 - top);
                    a[c] = (mixed / alpha).round() as u8;
                }
                a[3] = (alpha * 255.0).round() as u8;
            }
        }
    }
}

fn trim(src: &Rgba) -> Band {
    let (w, h) = (src.width as usize, src.height as usize);
    let solid = |x: usize, y: usize| src.data[(y * w + x) * 4 + 3] > 0;
    let rows: Vec<usize> = (0..h).filter(|y| (0..w).any(|x| solid(x, *y))).collect();
    let cols: Vec<usize> = (0..w).filter(|x| (0..h).any(|y| solid(*x, y))).collect();
    let (Some(&top), Some(&left)) = (rows.first(), cols.first()) else {
        return Band {
            picture: Rgba::default(),
            x: 0,
            y: 0,
        };
    };
    let (bottom, right) = (rows[rows.len() - 1], cols[cols.len() - 1]);
    let data = (top..=bottom)
        .flat_map(|y| {
            src.data[(y * w + left) * 4..(y * w + right + 1) * 4]
                .iter()
                .copied()
        })
        .collect();
    Band {
        picture: Rgba {
            data,
            width: (right - left + 1) as u32,
            height: (bottom - top + 1) as u32,
        },
        x: left as u32,
        y: top as u32,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_halves_of_a_torn_island_add_up_to_it() {
        let whole = island("netherrush", 0, 120).picture;
        let (mut left, mut right) = (whole.clone(), whole.clone());
        tear(&mut left, true);
        tear(&mut right, false);
        assert!(left.data != whole.data && right.data != whole.data);
        lay(&mut left, &right);
        assert_eq!(left.data, whole.data);
    }

    #[test]
    fn the_bands_of_an_island_add_up_to_it() {
        let whole = island("meadowcraft", 0, 160).picture;
        let mut sum = Rgba {
            data: vec![0; whole.data.len()],
            width: whole.width,
            height: whole.height,
        };
        let bands = bands("meadowcraft", 0, 160, 6);
        assert!(bands.len() > 3 && bands.len() <= 6);
        for band in &bands {
            let mut full = Rgba {
                data: vec![0; whole.data.len()],
                ..whole.clone()
            };
            for y in 0..band.picture.height as usize {
                let row = band.picture.width as usize * 4;
                let at = ((y + band.y as usize) * whole.width as usize + band.x as usize) * 4;
                full.data[at..at + row].copy_from_slice(&band.picture.data[y * row..(y + 1) * row]);
            }
            lay(&mut sum, &full);
        }
        let solid = |p: &Rgba| {
            p.data
                .as_chunks::<4>()
                .0
                .iter()
                .filter(|c| c[3] > 128)
                .count() as f64
        };
        let (a, b) = (solid(&whole), solid(&sum));
        assert!((a - b).abs() / a < 0.02, "{a} and {b}");
    }
}
