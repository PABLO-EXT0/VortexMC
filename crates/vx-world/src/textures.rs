//! 16x16 block faces, painted from a few colours and a seed.
use crate::{shade, Rng};

pub const SIZE: usize = 16;
pub type Texture = [[u8; 3]; SIZE * SIZE];

struct Painter {
    pixels: Texture,
    rng: Rng,
}

impl Painter {
    fn set(&mut self, x: usize, y: usize, color: u32, k: f64) {
        self.pixels[(y & 15) * SIZE + (x & 15)] = shade(color, k);
    }

    /// Calls `f` for every pixel; it returns the colour and how bright it is.
    fn each(&mut self, mut f: impl FnMut(usize, usize, &mut Rng) -> (u32, f64)) {
        for y in 0..SIZE {
            for x in 0..SIZE {
                let (color, k) = f(x, y, &mut self.rng);
                self.set(x, y, color, k);
            }
        }
    }

    fn noise(&mut self, colors: &[u32], amp: f64) {
        self.each(|_, _, r| (r.pick(colors), 1.0 - amp / 2.0 + r.roll() * amp));
    }

    fn specks(&mut self, base: &[u32], dots: &[u32], count: usize) {
        self.noise(base, 0.12);
        for _ in 0..count {
            let (x, y) = (
                (self.rng.roll() * 16.0) as usize,
                (self.rng.roll() * 16.0) as usize,
            );
            let color = self.rng.pick(dots);
            self.set(x, y, color, 1.0);
        }
    }

    /// A dirt side with a coat of `colors` hanging over its top edge.
    fn coat(&mut self, colors: &[u32], depth: usize, k: f64) {
        self.noise(DIRT, 0.14);
        for x in 0..SIZE {
            let d = depth + (self.rng.roll() * 3.0) as usize;
            for y in 0..d {
                let color = self.rng.pick(colors);
                self.set(x, y, color, k);
            }
        }
    }
}

const DIRT: &[u32] = &[0x8a5f3c, 0x7a5333, 0x966a45, 0x6d492c];
const STONE: &[u32] = &[0x83868c, 0x797c83, 0x8d9096];
const DEEP: &[u32] = &[0x494c55, 0x424550, 0x50535c];

fn sin(v: f64) -> f64 {
    v.sin()
}

/// The face called `name`. An unknown name gives plain stone.
pub fn texture(name: &str) -> Texture {
    let first = u32::from(name.bytes().next().unwrap_or(b's'));
    let mut p = Painter {
        pixels: [[0; 3]; SIZE * SIZE],
        rng: Rng::new(name.len() as u32 * 7919 + first * 131),
    };
    paint(&mut p, name);
    p.pixels
}

fn paint(p: &mut Painter, name: &str) {
    match name {
        "grassTop" => p.noise(&[0x7cc04b, 0x6fb342, 0x8acb57, 0x64a63b], 0.14),
        "grassSide" => p.coat(&[0x7cc04b, 0x6fb342, 0x64a63b], 3, 0.95),
        "snowSide" => p.coat(&[0xeef6fd], 4, 1.0),
        "dirt" => p.noise(DIRT, 0.14),
        "sand" => p.noise(&[0xecdba4, 0xe4d198, 0xf2e3b1], 0.07),
        "snow" => p.noise(&[0xf6fbff, 0xeaf3fb, 0xffffff], 0.04),
        "path" => p.noise(&[0xb39a63, 0xa68d58, 0xbfa66e], 0.14),
        "leaf" => p.noise(&[0x4f9a3a, 0x5dae44, 0x438832, 0x6cbd50], 0.2),
        "pine" => p.noise(&[0x2f6b4a, 0x387a55, 0x285d40, 0x43895f], 0.18),
        "jungle" => p.noise(&[0x3f9b35, 0x58b742, 0x327f2c, 0x76cc55], 0.2),
        "blossom" => p.noise(&[0xf3a9cf, 0xf7c1dd, 0xe88dbd, 0xfbd5e8], 0.1),
        "crimsonLeaf" => p.noise(&[0xa8202f, 0xc0303c, 0x8c1826, 0xd8483f], 0.16),
        "autumn" => p.noise(&[0xe08a2c, 0xef9f3c, 0xc96f22, 0xf6b955], 0.16),
        "obsidian" => p.noise(&[0x1b1330, 0x241a40, 0x120c22, 0x35265c], 0.14),
        "crimson" => p.noise(&[0x8b2437, 0xa12c40, 0x7a1d30, 0xb53a4b], 0.14),
        "netherrack" => p.noise(&[0x6d2f30, 0x7b3838, 0x5d2728, 0x874343], 0.14),
        "bedrock" => p.noise(&[0x2a2b2f, 0x55575e, 0x3b3d43, 0x1c1d20, 0x6e7078], 0.1),
        "end" => p.noise(&[0xe3e6aa, 0xd6da98, 0xeef0bd], 0.08),
        "moss" => p.noise(&[0x5f7f36, 0x6e9140, 0x52702e], 0.16),
        "coal" => p.specks(STONE, &[0x2a2b30, 0x1d1e22], 34),
        "gold" => p.specks(STONE, &[0xffd84a, 0xfff2a0, 0xe0a92e], 34),
        "emerald" => p.specks(STONE, &[0x3fe07a, 0x1fae55, 0xb6ffd0], 30),
        "redOre" => p.specks(DEEP, &[0xff4635, 0xc4241a], 32),
        _ => paint_patterned(p, name),
    }
}

/// Faces drawn from a formula rather than plain noise.
fn paint_patterned(p: &mut Painter, name: &str) {
    match name {
        "deep" => p.each(|x, y, r| {
            let c = if (y * 3 + (x >> 2)) % 7 == 0 {
                0x33363e
            } else {
                r.pick(DEEP)
            };
            (c, 0.94 + r.roll() * 0.1)
        }),
        "cobble" => p.each(|x, y, r| {
            let v =
                sin(x as f64 * 1.3 + (y >> 2) as f64 * 2.0) + sin(y as f64 * 1.5 + (x >> 2) as f64);
            let c = if v > 1.0 {
                0xa3a6ab
            } else if v > -0.6 {
                0x85888e
            } else {
                0x5e6167
            };
            (c, 0.94 + r.roll() * 0.12)
        }),
        "water" => p.each(|x, y, r| {
            let v = sin(x as f64 * 0.8 + sin(y as f64 * 0.9) * 1.6);
            (
                if v > 0.75 { 0x8fe0ee } else { 0x3fa9d4 },
                0.95 + r.roll() * 0.08,
            )
        }),
        "lava" => p.each(|x, y, r| {
            let v = sin(x as f64 * 0.7 + sin(y as f64 * 0.6) * 2.0);
            let c = if v > 0.7 {
                0xffe077
            } else if v > -0.2 {
                0xff9a2e
            } else {
                0xf2641c
            };
            (c, 0.96 + r.roll() * 0.06)
        }),
        "log" => p.each(|x, _, r| {
            (
                if x % 4 == 0 { 0x4c361f } else { 0x6d5130 },
                0.9 + r.roll() * 0.16,
            )
        }),
        "logTop" => p.each(|x, y, r| {
            let ring = (x as f64 - 7.5).abs().max((y as f64 - 7.5).abs()) % 3.0;
            (
                if ring < 1.5 { 0xb58d55 } else { 0x94703f },
                0.95 + r.roll() * 0.08,
            )
        }),
        "palm" => p.each(|_, y, r| {
            (
                if y % 5 == 0 { 0x7a5a34 } else { 0xa8824e },
                0.92 + r.roll() * 0.12,
            )
        }),
        "plank" => planks(p, 0x7d5a33, [0xb58a55, 0xa97e4b, 0xbf9560]),
        "dark" => planks(p, 0x33241a, [0x573d29, 0x4d3523, 0x604530]),
        "roof" => tiles(p, 0x8b3527, &[0xc4543d, 0xb84a35, 0xcf6148]),
        "blue" => tiles(p, 0x2c3f7d, &[0x4a63b3, 0x415aa8, 0x546ec0]),
        "white" => p.each(|x, y, r| {
            (
                if x == 15 || y == 15 {
                    0xc9ccd6
                } else {
                    0xeceef3
                },
                0.97 + r.roll() * 0.04,
            )
        }),
        "window" => p.each(|x, y, _| {
            let frame = !(2..=13).contains(&x) || !(2..=13).contains(&y) || x == 7 || x == 8;
            (
                if frame {
                    0x6a4a2b
                } else if (x + y) % 9 < 2 {
                    0xfff3c4
                } else {
                    0xffd978
                },
                1.0,
            )
        }),
        "portal" => p.each(|x, y, r| {
            let v = sin(x as f64 * 0.8 + sin(y as f64 * 0.7) * 2.0);
            (
                if v > 0.3 { 0xc77bff } else { 0x7d2fd6 },
                0.92 + r.roll() * 0.16,
            )
        }),
        "farm" => p.each(|x, _, r| {
            (
                if x % 4 < 2 { 0x5b3c25 } else { 0x6f4b30 },
                0.92 + r.roll() * 0.14,
            )
        }),
        "redLamp" => p.each(|x, y, r| {
            let c = if edge(x, y) {
                0x5b1512
            } else if (x + y) % 5 != 0 {
                0xff5a45
            } else {
                0xffb09c
            };
            (c, 0.95 + r.roll() * 0.08)
        }),
        "amethyst" => p.each(|x, y, r| {
            let (x, y) = (x as f64, y as f64);
            let v = sin(x * 1.7 + y * 0.9) + sin(x * 0.6 - y * 1.5);
            let c = if v > 0.9 {
                0xe3c2ff
            } else if v > 0.2 {
                0xb98af0
            } else if v > -0.7 {
                0x9365d6
            } else {
                0x6f45b4
            };
            (c, 0.94 + r.roll() * 0.12)
        }),
        "lamp" => p.each(|x, y, r| {
            let c = if edge(x, y) {
                0x6b3b22
            } else if x % 5 == 0 || y % 5 == 0 {
                0xb86a2c
            } else if x % 5 + y % 5 < 5 {
                0xffe39a
            } else {
                0xffbf5e
            };
            (c, 0.94 + r.roll() * 0.12)
        }),
        "brick" => p.each(|x, y, r| {
            let row = y >> 2;
            let shift = x + (row % 2) * 4;
            let c = if y % 4 == 3 || shift % 8 == 7 {
                0xc5ada0
            } else {
                [0xa8553f, 0xb8614a, 0x994a37][(row * 5 + (shift >> 3) * 3) % 3]
            };
            (c, 0.92 + r.roll() * 0.14)
        }),
        "magma" => p.each(|x, y, r| {
            let (x, y) = (x as f64, y as f64);
            let v =
                (sin(x * 0.9 + sin(y * 0.8) * 2.0) + (y * 1.1 + sin(x * 0.7) * 1.6).cos()).abs();
            let c = if v < 0.22 {
                0xffd65a
            } else if v < 0.5 {
                0xff8a2b
            } else if v < 0.75 {
                0xc9421a
            } else {
                r.pick(&[0x48201d, 0x38181a])
            };
            (c, 0.94 + r.roll() * 0.1)
        }),
        "iron" => p.each(|_, y, r| {
            (
                0xd9dadd,
                if y % 5 == 4 {
                    0.82
                } else {
                    0.96 + r.roll() * 0.07
                },
            )
        }),
        "copper" => p.each(|x, y, r| {
            let c = if r.roll() < 0.16 {
                0x5fa890
            } else if x % 8 == 7 || y % 8 == 7 {
                0xa4563a
            } else {
                0xd5805c
            };
            (c, 0.94 + r.roll() * 0.12)
        }),
        "shelf" => p.each(|x, y, _| {
            const BOOKS: [u32; 6] = [0xa33b32, 0x3d6fa8, 0x4f8f46, 0xc49a3c, 0x7a4c93, 0xd8d0bd];
            let (yy, half) = (y % 8, y >> 3);
            let c = if yy == 0 || yy == 7 || x == 0 || x == 15 {
                0xa97e4b
            } else if yy == 1 && (x * 7 + half) % 5 == 0 {
                0x3d2a18
            } else {
                BOOKS[(x * 5 + half * 3 + (x >> 1)) % 6]
            };
            (c, if x % 2 == 1 { 0.9 } else { 1.0 })
        }),
        "ice" => ice(p),
        "diamond" => diamond(p),
        _ => p.noise(&[0x83868c, 0x797c83, 0x8d9096, 0x74777d], 0.1),
    }
}

fn edge(x: usize, y: usize) -> bool {
    x == 0 || y == 0 || x == 15 || y == 15
}

fn planks(p: &mut Painter, gap: u32, wood: [u32; 3]) {
    p.each(|x, y, r| {
        let c = if y % 4 == 3 {
            gap
        } else {
            wood[((x >> 2) ^ (y >> 2)) % 3]
        };
        (c, 0.94 + r.roll() * 0.1)
    });
}

fn tiles(p: &mut Painter, gap: u32, clay: &[u32]) {
    p.each(|x, y, r| {
        let joint = y % 4 == 3 || (x + (y >> 2) * 4) % 8 == 7;
        (
            if joint { gap } else { r.pick(clay) },
            0.95 + r.roll() * 0.08,
        )
    });
}

fn ice(p: &mut Painter) {
    p.noise(&[0x9fd0fb, 0x93c6f8, 0xacd9ff], 0.06);
    for (x, y, n, dx, dy) in [
        (2, 3, 6, 1, 1),
        (9, 2, 5, 1, 0),
        (5, 12, 7, 1, -1),
        (11, 9, 4, 0, 1),
        (1, 9, 3, 1, 0),
    ] {
        for i in 0..n {
            p.set((x + dx * i) as usize, (y + dy * i) as usize, 0xdcf1ff, 1.0);
        }
    }
}

fn diamond(p: &mut Painter) {
    p.each(|x, y, r| {
        let c = if (y + (x >> 2)) % 5 == 0 {
            0x393b42
        } else {
            r.pick(&[0x4d4f58, 0x575963, 0x45474f])
        };
        (c, 0.92 + r.roll() * 0.14)
    });
    for (x, y) in [(3, 3), (10, 2), (6, 8), (12, 10), (3, 12)] {
        for (a, b, c) in [
            (0, 0, 0xd8fffb),
            (1, 0, 0x6bf0e6),
            (2, 0, 0x35c9c4),
            (0, 1, 0x6bf0e6),
            (1, 1, 0x35c9c4),
            (-1, 1, 0x249c9b),
            (1, 2, 0x249c9b),
        ] {
            p.set((x + a) as usize, (y + b) as usize, c, 1.0);
        }
    }
}
