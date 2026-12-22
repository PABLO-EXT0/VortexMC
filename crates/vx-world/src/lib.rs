//! The drawn world behind the launcher: floating islands, the ground under them, the sky strip and the colours that
//! go with a wallpaper. Everything is plain pixels made in code, so it can run on a worker thread and needs no picture
//! files. The Slint side (`crates/vx-ui-world`) only wraps the results.

pub mod ground;
pub mod islands;
pub mod iso;
pub mod palette;
pub mod pick;
pub mod sky;
pub mod textures;
pub mod voxels;

/// Straight-alpha RGBA pixels, row by row.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Rgba {
    pub data: Vec<u8>,
    pub width: u32,
    pub height: u32,
}

/// Opaque RGB pixels, row by row.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Rgb {
    pub data: Vec<u8>,
    pub width: u32,
    pub height: u32,
}

/// The small repeatable random source every drawing uses: one seed always draws the same picture.
#[derive(Clone, Debug)]
pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u32) -> Self {
        Self(u64::from(seed.max(1)))
    }

    /// The next number in 0..1.
    pub fn roll(&mut self) -> f64 {
        self.0 = self.0 * 16_807 % 2_147_483_647;
        self.0 as f64 / 2_147_483_647.0
    }

    pub fn pick<T: Copy>(&mut self, items: &[T]) -> T {
        items[((self.roll() * items.len() as f64) as usize).min(items.len() - 1)]
    }
}

/// `0xRRGGBB` with every channel multiplied by `k`.
pub(crate) fn shade(color: u32, k: f64) -> [u8; 3] {
    [16, 8, 0].map(|bits| (f64::from((color >> bits) & 0xFF) * k).clamp(0.0, 255.0) as u8)
}

/// `under` with `over` laid on top at `alpha` (0 to 1).
pub(crate) fn mix(under: [u8; 3], over: [u8; 3], alpha: f64) -> [u8; 3] {
    let mut out = [0; 3];
    for i in 0..3 {
        out[i] = (f64::from(under[i]) + (f64::from(over[i]) - f64::from(under[i])) * alpha)
            .round()
            .clamp(0.0, 255.0) as u8;
    }
    out
}
