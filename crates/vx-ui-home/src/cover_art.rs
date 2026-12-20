//! Procedural Minecraft-style cover art for instances without a picture. Every pixel is drawn here from
//! plain shapes and seeded noise, so no Mojang textures are used. The same seed always gives the same picture.

use std::collections::HashMap;
use std::sync::Mutex;
use vx_ui_skin::cover::Picture;

/// The pixel scene is drawn at this size, then scaled up with nearest neighbour.
pub const BASE_W: usize = 48;
pub const BASE_H: usize = 27;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Biome {
    Plains,
    Desert,
    Snowy,
    Ocean,
    Nether,
    End,
    Mountains,
    Cave,
}

const BIOMES: [Biome; 8] = [
    Biome::Plains,
    Biome::Desert,
    Biome::Snowy,
    Biome::Ocean,
    Biome::Nether,
    Biome::End,
    Biome::Mountains,
    Biome::Cave,
];

/// The biome a seed draws. Picked by hash, so the same id always gets the same scene.
pub fn biome_for(seed: &str) -> Biome {
    BIOMES[(seed_hash(seed) % BIOMES.len() as u64) as usize]
}

fn seed_hash(seed: &str) -> u64 {
    // FNV-1a, then a splitmix finaliser so short ids spread over every biome.
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in seed.bytes() {
        h ^= u64::from(b);
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    mix(h)
}

fn mix(mut z: u64) -> u64 {
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    z ^ (z >> 31)
}

/// A small deterministic generator (splitmix64) for the scene's noise and placements.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        mix(self.0)
    }

    fn below(&mut self, n: u32) -> u32 {
        (self.next() % u64::from(n.max(1))) as u32
    }

    /// The colour with every channel moved up to `amp` either way.
    fn jitter(&mut self, base: [u8; 3], amp: i32) -> [u8; 3] {
        let bits = self.next();
        let span = (2 * amp + 1) as u64;
        let mut out = base;
        for (c, channel) in out.iter_mut().enumerate() {
            let step = ((bits >> (c * 16)) & 0xFFFF) % span;
            let v = i32::from(*channel) + step as i32 - amp;
            *channel = v.clamp(0, 255) as u8;
        }
        out
    }
}

/// The scene canvas: a grid of RGB pixels plus the generator that adds texture.
struct Canvas {
    px: Vec<[u8; 3]>,
    rng: Rng,
}

impl Canvas {
    fn new(seed: u64) -> Self {
        Canvas {
            px: vec![[0, 0, 0]; BASE_W * BASE_H],
            rng: Rng(seed),
        }
    }

    /// Writes one pixel, ignoring anything outside the canvas.
    fn put(&mut self, x: i32, y: i32, c: [u8; 3]) {
        if (0..BASE_W as i32).contains(&x) && (0..BASE_H as i32).contains(&y) {
            self.px[y as usize * BASE_W + x as usize] = c;
        }
    }

    /// A textured rectangle: every pixel gets its own noise, so blocks read as blocks.
    fn block(&mut self, x: i32, y: i32, w: i32, h: i32, base: [u8; 3], amp: i32) {
        for yy in y..y + h {
            for xx in x..x + w {
                let c = self.rng.jitter(base, amp);
                self.put(xx, yy, c);
            }
        }
    }

    /// A vertical colour ramp over the rows `0..rows`, from `top` to `bottom`.
    fn sky(&mut self, top: [u8; 3], bottom: [u8; 3], rows: i32) {
        for y in 0..rows {
            let t = y as f32 / (rows - 1).max(1) as f32;
            let c = lerp(top, bottom, t);
            for x in 0..BASE_W as i32 {
                self.put(x, y, c);
            }
        }
    }

    /// Scatters `count` single pixels of `c` at random places inside the box (`x`, `y`, `w`, `h`).
    fn speckle(&mut self, x: i32, y: i32, w: i32, h: i32, c: [u8; 3], count: u32) {
        for _ in 0..count {
            let px = x + self.rng.below(w as u32) as i32;
            let py = y + self.rng.below(h as u32) as i32;
            self.put(px, py, c);
        }
    }
}

fn lerp(a: [u8; 3], b: [u8; 3], t: f32) -> [u8; 3] {
    let mix = |p: u8, q: u8| (f32::from(p) + (f32::from(q) - f32::from(p)) * t).round() as u8;
    [mix(a[0], b[0]), mix(a[1], b[1]), mix(a[2], b[2])]
}

/// Draws the whole scene for `seed` at the base size.
fn base_scene(seed: &str) -> Vec<[u8; 3]> {
    let biome = biome_for(seed);
    let mut cv = Canvas::new(seed_hash(seed) ^ 0x5EED);
    match biome {
        Biome::Plains => plains(&mut cv),
        Biome::Desert => desert(&mut cv),
        Biome::Snowy => snowy(&mut cv),
        Biome::Ocean => ocean(&mut cv),
        Biome::Nether => nether(&mut cv),
        Biome::End => end(&mut cv),
        Biome::Mountains => mountains(&mut cv),
        Biome::Cave => cave(&mut cv),
    }
    cv.px
}

const GRASS: [u8; 3] = [0x5D, 0xA3, 0x3A];
const DIRT: [u8; 3] = [0x7A, 0x56, 0x36];
const STONE: [u8; 3] = [0x7F, 0x7F, 0x82];

fn plains(cv: &mut Canvas) {
    cv.sky([0x6E, 0xB6, 0xF0], [0xC4, 0xE8, 0xFF], 19);
    cv.block(38, 3, 4, 4, [0xFF, 0xF6, 0xB0], 4);
    cv.block(0, 19, BASE_W as i32, 1, GRASS, 14);
    cv.block(0, 20, BASE_W as i32, 2, DIRT, 10);
    cv.block(0, 22, BASE_W as i32, 5, STONE, 12);
    // Oak tree: a log with a rounded crown.
    cv.block(10, 12, 2, 7, [0x6B, 0x4A, 0x2B], 6);
    for y in 5..12 {
        let half = if !(7..=10).contains(&y) { 2 } else { 4 };
        cv.block(12 - half + 1, y, 2 * half, 1, [0x3E, 0x8E, 0x2E], 18);
    }
}

/// The dune height for column `x`: two sine waves over the sand.
fn dune(x: i32) -> i32 {
    let t = x as f32;
    15 + (3.0 * (t * 0.22 + 0.6).sin() + 2.0 * (t * 0.07 + 1.9).sin()).round() as i32
}

fn desert(cv: &mut Canvas) {
    cv.sky([0x7C, 0xC8, 0xFF], [0xFF, 0xE9, 0xB0], 16);
    cv.block(36, 2, 3, 3, [0xFF, 0xF2, 0xA0], 3);
    for x in 0..BASE_W as i32 {
        let top = dune(x);
        cv.block(x, top, 1, 1, [0xE3, 0xC4, 0x7A], 10);
        cv.block(x, top + 1, 1, BASE_H as i32, [0xE3, 0xC4, 0x7A], 10);
        cv.block(x, top + 5, 1, BASE_H as i32, [0xC9, 0xA6, 0x60], 8);
    }
    // Cactus standing on the dune, with two arms.
    let base = dune(12);
    cv.block(12, base - 9, 2, 9, [0x3F, 0x8A, 0x3A], 8);
    cv.block(10, base - 6, 2, 2, [0x3F, 0x8A, 0x3A], 8);
    cv.block(10, base - 8, 1, 2, [0x3F, 0x8A, 0x3A], 8);
    cv.block(14, base - 5, 2, 2, [0x3F, 0x8A, 0x3A], 8);
    cv.block(15, base - 7, 1, 2, [0x3F, 0x8A, 0x3A], 8);
}

fn snowy(cv: &mut Canvas) {
    cv.sky([0xA8, 0xD8, 0xF5], [0xE6, 0xF6, 0xFF], 18);
    cv.block(0, 18, BASE_W as i32, 2, [0xF4, 0xFA, 0xFF], 6);
    cv.block(0, 20, BASE_W as i32, 2, DIRT, 10);
    cv.block(0, 22, BASE_W as i32, 5, STONE, 12);
    // Spruce: stacked tiers of dark needles, each tier edged with snow.
    cv.block(32, 12, 2, 7, [0x5A, 0x3E, 0x24], 6);
    for r in 0..13 {
        let half = r / 3;
        let c = if r % 4 == 0 {
            [0xEA, 0xF4, 0xFA]
        } else {
            [0x1F, 0x4E, 0x33]
        };
        cv.block(33 - half, 1 + r, 2 * half + 2, 1, c, 8);
    }
}

fn ocean(cv: &mut Canvas) {
    cv.sky([0x8E, 0xC5, 0xFF], [0xBF, 0xE4, 0xFF], 9);
    cv.block(0, 9, BASE_W as i32, 14, [0x2A, 0x7F, 0xD0], 6);
    cv.block(0, 16, BASE_W as i32, 7, [0x17, 0x4E, 0x9A], 6);
    cv.block(0, 23, BASE_W as i32, 4, [0xE2, 0xCB, 0x8A], 8);
    // Kelp fronds rising from the sand, and a coral head.
    for (x, top) in [(19, 13), (21, 15)] {
        cv.block(x, top, 1, 23 - top, [0x2F, 0x7A, 0x3A], 8);
    }
    cv.block(35, 20, 3, 3, [0xE0, 0x54, 0x8A], 10);
    cv.speckle(0, 9, BASE_W as i32, 2, [0xE8, 0xF6, 0xFF], 10);
}

fn nether(cv: &mut Canvas) {
    cv.sky([0x3B, 0x0A, 0x0A], [0x7A, 0x1E, 0x12], 16);
    cv.block(0, 14, BASE_W as i32, 9, [0x6E, 0x2C, 0x2C], 14);
    cv.speckle(0, 14, BASE_W as i32, 9, [0x4A, 0x1A, 0x1A], 90);
    cv.block(0, 23, BASE_W as i32, 4, [0xFF, 0x7A, 0x12], 22);
    cv.speckle(0, 23, BASE_W as i32, 4, [0xFF, 0xC2, 0x4A], 40);
    // Glowstone clinging to the ceiling.
    cv.speckle(4, 12, 8, 2, [0xFF, 0xD2, 0x7A], 6);
}

fn end(cv: &mut Canvas) {
    cv.sky([0x12, 0x0A, 0x22], [0x2A, 0x14, 0x46], BASE_H as i32);
    cv.speckle(0, 0, BASE_W as i32, 14, [0xFF, 0xFF, 0xFF], 22);
    cv.speckle(0, 0, BASE_W as i32, 14, [0xC8, 0xB8, 0xFF], 10);
    // End stone island, narrowing toward its base.
    for y in 17..BASE_H as i32 {
        let half = (14 - (y - 17) * 3 / 2).max(1);
        cv.block(24 - half, y, 2 * half, 1, [0xE3, 0xE3, 0xA0], 8);
    }
    // Obsidian pillar with a purple crown.
    cv.block(8, 9, 3, 13, [0x1B, 0x12, 0x30], 6);
    cv.block(8, 9, 3, 1, [0x7A, 0x3F, 0xB0], 10);
}

fn mountains(cv: &mut Canvas) {
    cv.sky([0x7A, 0xB8, 0xF5], [0xD8, 0xEE, 0xFF], 20);
    // Two stone peaks, the taller one in front-left. Each row widens down to the ground.
    for (cx, top, stone) in [(14, 4, [0x7A, 0x7F, 0x88]), (34, 9, [0x6A, 0x6F, 0x78])] {
        for y in top..24 {
            let half = (y - top) * 2 / 3;
            let c = if y < top + 4 {
                [0xF2, 0xF6, 0xFA]
            } else {
                stone
            };
            cv.block(cx - half, y, 2 * half + 1, 1, c, 6);
        }
    }
    cv.block(0, 24, BASE_W as i32, 3, GRASS, 12);
}

fn cave(cv: &mut Canvas) {
    cv.block(0, 0, BASE_W as i32, BASE_H as i32, [0x4A, 0x4A, 0x4F], 14);
    cv.speckle(0, 0, BASE_W as i32, BASE_H as i32, [0x36, 0x36, 0x3A], 120);
    // Ore veins: each ore is a few clustered pixels.
    let ores: [([u8; 3], u32); 4] = [
        ([0x2A, 0x2A, 0x2A], 4), // coal
        ([0xD8, 0xAF, 0x93], 3), // iron
        ([0xFC, 0xEE, 0x4B], 2), // gold
        ([0x5D, 0xEC, 0xF5], 2), // diamond
    ];
    for (colour, veins) in ores {
        for _ in 0..veins {
            let x = cv.rng.below(BASE_W as u32 - 3) as i32;
            let y = cv.rng.below(BASE_H as u32 - 6) as i32;
            cv.block(x, y, 2, 2, colour, 5);
            cv.speckle(x - 1, y - 1, 4, 4, colour, 2);
        }
    }
    // A lava pool at the bottom of the cave.
    cv.block(14, 25, 20, 2, [0xFF, 0x7A, 0x12], 22);
}

/// Scales the base scene to `w` by `h` with nearest neighbour. It covers the box and crops the overflow evenly,
/// so the picture keeps its proportions in a tall or wide card.
fn scale_cover(base: &[[u8; 3]], w: usize, h: usize) -> Vec<u8> {
    let scale = (w as f64 / BASE_W as f64).max(h as f64 / BASE_H as f64);
    let ox = (w as f64 - BASE_W as f64 * scale) / 2.0;
    let oy = (h as f64 - BASE_H as f64 * scale) / 2.0;
    let mut out = Vec::with_capacity(w * h * 4);
    for y in 0..h {
        let by = (((y as f64 + 0.5 - oy) / scale).floor().max(0.0) as usize).min(BASE_H - 1);
        for x in 0..w {
            let bx = (((x as f64 + 0.5 - ox) / scale).floor().max(0.0) as usize).min(BASE_W - 1);
            let [r, g, b] = base[by * BASE_W + bx];
            out.extend_from_slice(&[r, g, b, 0xFF]);
        }
    }
    out
}

/// RGBA bytes (`w * h * 4`) of the generated cover for `seed`. Sizes are at least 1 by 1.
pub fn rgba(seed: &str, w: u32, h: u32) -> Vec<u8> {
    let (w, h) = (w.max(1) as usize, h.max(1) as usize);
    scale_cover(&base_scene(seed), w, h)
}

type Pixels = slint::SharedPixelBuffer<slint::Rgba8Pixel>;

/// Generated pictures keyed by (id, width, height).
type CoverCache = HashMap<(String, u32, u32), Pixels>;

static CACHE: Mutex<Option<CoverCache>> = Mutex::new(None);

/// The generated cover for an instance id, fitted to `size`. Cached per id and size, so the scene is drawn once.
/// Safe on a worker thread: the result is plain pixels, wrapped for Slint by `Picture::into_image`.
pub fn picture(seed: &str, size: (u32, u32)) -> Picture {
    let (w, h) = (size.0.max(1), size.1.max(1));
    let key = (seed.to_owned(), w, h);
    let mut guard = CACHE.lock().unwrap_or_else(|e| e.into_inner());
    let cache = guard.get_or_insert_with(HashMap::new);
    let pixels = cache
        .entry(key)
        .or_insert_with(|| {
            let mut buf = Pixels::new(w, h);
            buf.make_mut_bytes().copy_from_slice(&rgba(seed, w, h));
            buf
        })
        .clone();
    Picture {
        source: format!("generated:{seed}"),
        pixels: Ok(pixels),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn same_seed_gives_same_pixels() {
        assert_eq!(rgba("inst-alpha", 96, 54), rgba("inst-alpha", 96, 54));
    }

    #[test]
    fn different_seeds_give_different_pixels() {
        assert_ne!(rgba("inst-alpha", 96, 54), rgba("inst-beta", 96, 54));
        assert_ne!(rgba("northstar", 96, 54), rgba("winterhold", 96, 54));
    }

    #[test]
    fn output_has_the_requested_size_and_opaque_alpha() {
        let bytes = rgba("cherry-grove", 540, 398);
        assert_eq!(bytes.len(), 540 * 398 * 4);
        assert!(bytes.iter().skip(3).step_by(4).all(|a| *a == 0xFF));
        assert_eq!(rgba("x", 0, 0).len(), 4);
    }

    #[test]
    fn picture_is_cached_and_sized() {
        let a = picture("sky-factory", (279, 398));
        let b = picture("sky-factory", (279, 398));
        let (pa, pb) = (a.pixels.expect("generated"), b.pixels.expect("generated"));
        assert_eq!((pa.width(), pa.height()), (279, 398));
        assert!(pa.as_slice() == pb.as_slice());
    }

    #[test]
    fn every_biome_is_drawn_by_some_seed() {
        let mut seen = std::collections::HashSet::new();
        for i in 0..400 {
            seen.insert(format!("{:?}", biome_for(&format!("instance-{i}"))));
        }
        assert_eq!(seen.len(), 8, "biomes seen: {seen:?}");
    }
}
