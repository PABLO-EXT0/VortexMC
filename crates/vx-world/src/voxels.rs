//! A small voxel scene and the brushes the islands are built with. x runs down-right, y down-left, z up.
use crate::Rng;
use std::collections::HashMap;

pub type Block = &'static str;
type Spot = (i32, i32, i32);

/// Builds the blocks of one island. `mirror` swaps x and y, which turns a design into its mirror image.
pub struct World {
    pub radius: i32,
    pub rng: Rng,
    seed: f64,
    mirror: bool,
    blocks: HashMap<Spot, Block>,
}

/// The shape of an island's underside: what the layers are made of and how deep they hang.
pub struct Crust<'a> {
    pub under: Block,
    pub rock: Block,
    pub ores: &'a [Block],
    pub depth: f64,
}

/// A small building: corner, footprint, wall height and its three blocks.
pub struct House {
    pub at: Spot,
    pub size: (i32, i32, i32),
    pub wall: Block,
    pub roof: Block,
    pub corner: Block,
}

impl World {
    pub fn new(radius: i32, seed: u32, mirror: bool) -> Self {
        Self {
            radius,
            rng: Rng::new(seed),
            seed: f64::from(seed),
            mirror,
            blocks: HashMap::new(),
        }
    }

    fn spot(&self, x: i32, y: i32, z: i32) -> Spot {
        if self.mirror {
            (y, x, z)
        } else {
            (x, y, z)
        }
    }

    pub fn set(&mut self, x: i32, y: i32, z: i32, block: Block) {
        let spot = self.spot(x, y, z);
        self.blocks.insert(spot, block);
    }

    fn get(&self, x: i32, y: i32, z: i32) -> Option<Block> {
        self.blocks.get(&self.spot(x, y, z)).copied()
    }

    /// The finished blocks, with their real (already mirrored) positions.
    pub fn blocks(&self) -> &HashMap<Spot, Block> {
        &self.blocks
    }

    /// The heights that hold at least one block, lowest first.
    pub fn levels(&self) -> Vec<i32> {
        let mut rows: Vec<i32> = self.blocks.keys().map(|(_, _, z)| *z).collect();
        rows.sort_unstable();
        rows.dedup();
        rows
    }

    /// The floating land: a wobbly disc whose underside narrows to a point. `top` names the surface block by
    /// position and distance from the middle.
    pub fn base(&mut self, crust: &Crust, top: impl Fn(i32, i32, f64) -> Block) {
        let r = self.radius;
        for x in -r..=r {
            for y in -r..=r {
                let a = f64::from(y).atan2(f64::from(x));
                let d = f64::from(x).hypot(f64::from(y))
                    + (a * 3.0 + self.seed).sin() * 0.7
                    + (a * 5.0).sin() * 0.45;
                if d > f64::from(r) {
                    continue;
                }
                let deep = (f64::from(r) - d) * 1.15 * crust.depth + self.rng.roll() * 2.2;
                self.set(x, y, 0, top(x, y, d));
                for k in 1..=(deep as i32).max(1) {
                    let block = if k < 2 {
                        crust.under
                    } else if !crust.ores.is_empty() && self.rng.roll() < 0.16 {
                        self.rng.pick(crust.ores)
                    } else {
                        crust.rock
                    };
                    self.set(x, y, -k, block);
                }
            }
        }
    }

    pub fn fill(&mut self, a: Spot, b: Spot, block: Block) {
        for x in a.0..=b.0 {
            for y in a.1..=b.1 {
                for z in a.2..=b.2 {
                    self.set(x, y, z, block);
                }
            }
        }
    }

    pub fn tree(&mut self, (x, y, z): Spot, height: i32, leaf: Block, log: Block) {
        self.fill((x, y, z), (x, y, z + height - 1), log);
        for k in -1..3 {
            let q: i32 = if k < 1 { 2 } else { 1 };
            for i in -q..=q {
                for j in -q..=q {
                    let ragged = if k == 2 || self.rng.roll() < 0.4 {
                        0
                    } else {
                        -1
                    };
                    let trunk = i == 0 && j == 0 && k < 1;
                    if i.abs() + j.abs() < q * 2 - ragged && !trunk {
                        self.set(x + i, y + j, z + height - 1 + k, leaf);
                    }
                }
            }
        }
    }

    pub fn pine(&mut self, (x, y, z): Spot, height: i32, tip: Block) {
        self.fill((x, y, z), (x, y, z + height - 1), "log");
        for k in 1..=height {
            let left = height - k;
            let q: i32 = if left == 0 {
                0
            } else if left % 2 == 1 {
                1 + i32::from(left > 3)
            } else {
                i32::from(left > 2)
            };
            for i in -q..=q {
                for j in -q..=q {
                    if i.abs() + j.abs() <= q + i32::from(q > 1)
                        && (i != 0 || j != 0 || k == height)
                    {
                        self.set(x + i, y + j, z + k, "pine");
                    }
                }
            }
        }
        self.set(x, y, z + height + 1, tip);
    }

    pub fn palm(&mut self, (x, y, z): Spot, height: i32) {
        for k in 0..height {
            self.set(x + i32::from(k * 2 > height), y, z + k, "palm");
        }
        let (x, z) = (x + 1, z + height);
        self.set(x, y, z, "jungle");
        for (i, j) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
            self.set(x + i, y + j, z, "jungle");
            self.set(x + 2 * i, y + 2 * j, z, "jungle");
            self.set(x + 3 * i, y + 3 * j, z - 1, "jungle");
        }
    }

    pub fn house(&mut self, h: &House) {
        let ((x0, y0, z), (wx, wy, tall)) = (h.at, h.size);
        let (x1, y1) = (x0 + wx - 1, y0 + wy - 1);
        self.fill((x0, y0, z), (x1, y1, z + tall - 1), h.wall);
        for (x, y) in [(x0, y0), (x1, y0), (x0, y1), (x1, y1)] {
            self.fill((x, y, z), (x, y, z + tall - 1), h.corner);
        }
        self.set(x1, (y0 + y1) >> 1, z + 1, "window");
        for x in (x0 + 1..x1).step_by(2) {
            self.set(x, y1, z + 1, "window");
        }
        for k in 0..=(wy + 1) >> 1 {
            if y0 - 1 + k > y1 + 1 - k {
                break;
            }
            for x in x0 - 1..=x1 + 1 {
                self.set(x, y0 - 1 + k, z + tall + k, h.roof);
                self.set(x, y1 + 1 - k, z + tall + k, h.roof);
            }
            for y in y0 + k..=y1 - k {
                for x in x0..=x1 {
                    self.set(x, y, z + tall + k, h.wall);
                }
            }
        }
    }

    /// A crystal: a tall core with shorter blocks leaning on it.
    pub fn spike(&mut self, (x, y, z): Spot, height: i32, block: Block) {
        for k in 0..height {
            self.set(x, y, z + k, block);
            if f64::from(k) < f64::from(height) * 0.45 {
                self.set(x + 1, y, z + k, block);
                self.set(x, y + 1, z + k, block);
            }
            if f64::from(k) < f64::from(height) * 0.2 {
                self.set(x - 1, y, z + k, block);
                self.set(x, y - 1, z + k, block);
            }
        }
    }

    /// Drops `count` small things on free ground of the kinds in `on`.
    pub fn scatter(&mut self, count: usize, items: &[Block], on: &[Block]) {
        let r = f64::from(self.radius);
        for _ in 0..count {
            let x = ((self.rng.roll() * 2.0 - 1.0) * r) as i32;
            let y = ((self.rng.roll() * 2.0 - 1.0) * r) as i32;
            if self.get(x, y, 0).is_some_and(|g| on.contains(&g)) && self.get(x, y, 1).is_none() {
                let item = self.rng.pick(items);
                self.set(x, y, 1, item);
            }
        }
    }
}
