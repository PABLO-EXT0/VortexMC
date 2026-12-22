//! The world below the grass, one 16-pixel tile per block: dirt, the mine (Discover), the geode (Player) and the lava
//! caves (Horizon), each with a dug-out room the page sits in. It is drawn small and shown with hard pixels.
use crate::palette::Palette;
use crate::textures::{texture, Texture};
use crate::{mix, shade, Rgb, Rgba, Rng};
use std::collections::HashMap;

/// Block rows in one screen, and screens in the world.
pub const ROWS: usize = 19;
pub const SCREENS: usize = 6;
/// The row the grass is on, counted from the top of the world.
pub const GRASS: usize = 2 * ROWS + 16;
const LAST: usize = ROWS * SCREENS;
const TILE: usize = 16;

pub struct Ground {
    /// From the grass row to the bottom of the world.
    pub earth: Rgb,
    /// Grass blades and flowers: one tile row that sits right above `earth`.
    pub flora: Rgba,
    /// A thin slice of the whole world for the sidebar.
    pub map: Rgba,
}

#[derive(Clone, Copy)]
struct Cell {
    block: &'static str,
    room: bool,
    screen: usize,
}

fn cells(columns: usize, rng: &mut Rng) -> Vec<Vec<Cell>> {
    let wall = columns - 2;
    (GRASS..LAST)
        .map(|y| {
            (0..columns)
                .map(|x| {
                    let (screen, q) = (y / ROWS, y % ROWS);
                    let (fx, fy) = (x as f64, y as f64);
                    let mut block = if y == GRASS {
                        "grassSide"
                    } else if y < 57 {
                        "dirt"
                    } else if y >= LAST - 2 {
                        "bedrock"
                    } else if fy < 74.0 + (fx * 0.6).sin() * 1.5 {
                        "stone"
                    } else if y < 95 {
                        if (fx * 0.9 + fy * 0.4).sin() > 0.05 {
                            "amethyst"
                        } else {
                            "deep"
                        }
                    } else {
                        "netherrack"
                    };
                    if block == "stone" && rng.roll() < 0.22 {
                        block = rng.pick(&["coal", "gold", "emerald", "copper", "diamond", "gold"]);
                    }
                    if block == "netherrack" && rng.roll() < 0.16 {
                        block = rng.pick(&["magma", "gold", "magma"]);
                    }
                    let room = screen > 2 && q > 0 && q < ROWS - 1 && x > 4 && x < wall;
                    if !room && screen == 3 && (x == 4 || x == wall) && (q == 4 || q == 13) {
                        block = "lamp";
                    }
                    Cell {
                        block,
                        room,
                        screen,
                    }
                })
                .collect()
        })
        .collect()
}

struct Tiles(HashMap<&'static str, Texture>);

impl Tiles {
    fn get(&mut self, name: &'static str) -> &Texture {
        self.0.entry(name).or_insert_with(|| texture(name))
    }
}

struct Sheet {
    data: Vec<u8>,
    width: usize,
    height: usize,
}

impl Sheet {
    fn edit(&mut self, x: usize, y: usize, f: impl FnOnce([u8; 3]) -> [u8; 3]) {
        let i = (y * self.width + x) * 3;
        let old = [self.data[i], self.data[i + 1], self.data[i + 2]];
        self.data[i..i + 3].copy_from_slice(&f(old));
    }

    /// Adds a round light.
    fn glow(&mut self, (cx, cy): (f64, f64), radius: f64, color: u32, strength: f64) {
        let light = shade(color, 1.0);
        for y in (cy - radius).max(0.0) as usize..((cy + radius) as usize).min(self.height) {
            for x in (cx - radius).max(0.0) as usize..((cx + radius) as usize).min(self.width) {
                let k = (1.0 - (x as f64 - cx).hypot(y as f64 - cy) / radius).max(0.0) * strength;
                self.edit(x, y, |c| {
                    let add =
                        |i: usize| (f64::from(c[i]) + f64::from(light[i]) * k).min(255.0) as u8;
                    [add(0), add(1), add(2)]
                });
            }
        }
    }
}

/// The block the player's figure stands on: three amethyst blocks side by side, lit from above.
pub fn plinth() -> Rgb {
    let block = texture("amethyst");
    let mut data = Vec::with_capacity(TILE * TILE * 9);
    for y in 0..TILE {
        let light = if y == 0 {
            1.3
        } else {
            1.06 - 0.36 * y as f64 / TILE as f64
        };
        for x in 0..TILE * 3 {
            let texel = block[y * TILE + x % TILE];
            data.extend(texel.map(|c| (f64::from(c) * light).min(255.0) as u8));
        }
    }
    Rgb {
        data,
        width: TILE as u32 * 3,
        height: TILE as u32,
    }
}

/// Paints the ground, `columns` blocks wide (34 fill a 16:9 window).
pub fn ground(palette: &Palette, columns: usize) -> Ground {
    let columns = columns.clamp(24, 96);
    let mut rng = Rng::new(91);
    let cells = cells(columns, &mut rng);
    let mut tiles = Tiles(HashMap::new());
    let mut sheet = Sheet {
        data: vec![0; columns * TILE * cells.len() * TILE * 3],
        width: columns * TILE,
        height: cells.len() * TILE,
    };
    for (row, line) in cells.iter().enumerate() {
        for (x, cell) in line.iter().enumerate() {
            tile(&mut sheet, &mut tiles, &mut rng, palette, (x, row), *cell);
            if cell.room {
                corner_shade(&mut sheet, &cells, x, row);
            }
        }
    }
    let row_of = |y: usize| ((y - GRASS) * TILE) as f64;
    let wall = columns - 2;
    for q in [4, 13] {
        for x in [4, wall] {
            sheet.glow(
                ((x * TILE + 8) as f64, row_of(57 + q) + 8.0),
                90.0,
                0xffb250,
                0.26,
            );
        }
    }
    let middle = (columns * TILE / 2) as f64;
    sheet.glow((middle, row_of(86)), 170.0, 0x965fff, 0.32);
    sheet.glow(((9 * TILE) as f64, row_of(LAST - 3)), 190.0, 0xff6e1e, 0.36);
    lava_floor(&mut sheet, &mut tiles, wall);
    Ground {
        flora: flora(columns, &mut rng),
        map: map(palette, &cells, &mut tiles),
        earth: Rgb {
            width: sheet.width as u32,
            height: sheet.height as u32,
            data: sheet.data,
        },
    }
}

fn tile(
    sheet: &mut Sheet,
    tiles: &mut Tiles,
    rng: &mut Rng,
    p: &Palette,
    (x, row): (usize, usize),
    cell: Cell,
) {
    let back = match cell.screen {
        3 if rng.roll() < 0.1 => rng.pick(&["coal", "gold", "emerald", "copper"]),
        3 => "stone",
        4 => "amethyst",
        _ => "obsidian",
    };
    let deepest = cell.screen == 5;
    let (name, veil, amount) = match (cell.room, deepest) {
        (true, true) => (back, 0x170d14, 0.82),
        (true, false) => (back, p.base, 0.74),
        (false, _) if row + GRASS < 57 => (cell.block, 0, 0.0),
        (false, _) => (cell.block, p.deep, 0.3),
    };
    let (tex, veil) = (*tiles.get(name), shade(veil, 1.0));
    for ty in 0..TILE {
        for tx in 0..TILE {
            sheet.edit(x * TILE + tx, row * TILE + ty, |_| {
                mix(tex[ty * TILE + tx], veil, amount)
            });
        }
    }
}

/// Darkens a room's edge next to its walls, so it looks dug out.
fn corner_shade(sheet: &mut Sheet, cells: &[Vec<Cell>], x: usize, row: usize) {
    let solid = |x: usize, row: usize| cells.get(row).is_some_and(|l| !l[x].room);
    let walls = [
        solid(x, row - 1),
        solid(x - 1, row),
        solid(x + 1, row),
        solid(x, row + 1),
    ];
    for depth in 0..5 {
        let dark = 0.4 - depth as f64 * 0.075;
        for i in 0..TILE {
            let spots = [
                (i, depth),
                (depth, i),
                (TILE - 1 - depth, i),
                (i, TILE - 1 - depth),
            ];
            for (_, (tx, ty)) in walls.iter().zip(spots).filter(|(wall, _)| **wall) {
                sheet.edit(x * TILE + tx, row * TILE + ty, |c| mix(c, [0; 3], dark));
            }
        }
    }
}

fn lava_floor(sheet: &mut Sheet, tiles: &mut Tiles, wall: usize) {
    let lava = *tiles.get("lava");
    let top = (LAST - 2 - GRASS) * TILE + 6;
    for x in 5..wall {
        for ty in 0..10 {
            for tx in 0..TILE {
                sheet.edit(x * TILE + tx, top + ty, |_| lava[ty * TILE + tx]);
            }
        }
    }
}

fn flora(columns: usize, rng: &mut Rng) -> Rgba {
    let width = columns * TILE;
    let mut out = Rgba {
        data: vec![0; width * TILE * 4],
        width: width as u32,
        height: TILE as u32,
    };
    let mut fill = |x: i64, y: usize, w: i64, h: usize, color: u32| {
        let c = shade(color, 1.0);
        for px in x.max(0)..(x + w).min(width as i64) {
            for py in y..(y + h).min(TILE) {
                let i = (py * width + px as usize) * 4;
                out.data[i..i + 4].copy_from_slice(&[c[0], c[1], c[2], 255]);
            }
        }
    };
    for _ in 0..columns * 9 / 5 {
        let x = (rng.roll() * width as f64) as i64;
        let tall = 2 + (rng.roll() * 6.0) as usize;
        let blade = rng.pick(&[0x6fb342, 0x8acb57, 0x5c9c3b]);
        fill(x, TILE - tall, 1, tall, blade);
        if rng.roll() < 0.35 {
            let petal = rng.pick(&[0xff6b5e, 0xffffff, 0xffd95c, 0xc9a0ff]);
            fill(x - 1, TILE - 2 - tall, 3, 3, petal);
        }
    }
    out
}

/// The sidebar slice: six blocks wide, sky with small islands above, the real ground below.
fn map(p: &Palette, cells: &[Vec<Cell>], tiles: &mut Tiles) -> Rgba {
    const WIDE: usize = 6 * TILE;
    let sky = mix(shade(p.field, 1.0), [255; 3], 0.38);
    let mut data: Vec<u8> = std::iter::repeat_n([sky[0], sky[1], sky[2], 255], WIDE * LAST * TILE)
        .flatten()
        .collect();
    let mut fill = |x: usize, y: usize, w: usize, h: usize, color: u32| {
        let c = shade(color, 1.0);
        for py in y..y + h {
            for px in x..(x + w).min(WIDE) {
                data[(py * WIDE + px) * 4..][..3].copy_from_slice(&c);
            }
        }
    };
    for (x, y, w) in [
        (4, 70, 34),
        (54, 130, 36),
        (12, 205, 30),
        (16, 400, 64),
        (8, 690, 34),
        (54, 740, 32),
    ] {
        fill(x, y, w, 16, 0x7cc04b);
        fill(x + 6, y + 16, w - 12, 20, 0x7a5333);
        fill(x + w * 3 / 10, y + 36, w * 2 / 5, 26, 0x6d7077);
    }
    for (row, line) in cells.iter().enumerate() {
        for x in 0..6 {
            let tex = tiles.get(line[if x == 5 { line.len() - 1 } else { x }].block);
            for ty in 0..TILE {
                for tx in 0..TILE {
                    let i = (((row + GRASS) * TILE + ty) * WIDE + x * TILE + tx) * 4;
                    data[i..i + 3].copy_from_slice(&tex[ty * TILE + tx]);
                }
            }
        }
    }
    Rgba {
        data,
        width: WIDE as u32,
        height: (LAST * TILE) as u32,
    }
}
