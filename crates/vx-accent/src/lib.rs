//! Wallpaper accent colour: the dominant vivid hue by area, and the readable clamp that keeps an accent legible as a
//! fill. Pure pixel maths with no image types, so the Slint skin (`vx-ui-skin`) and the launcher services (`vx-home`)
//! share one copy of the rules.

/// Hue bins around the colour wheel (12 degrees each).
const HUE_BINS: usize = 30;
/// Lightness bands per hue: dark, mid and light.
const LIGHT_BANDS: usize = 3;
/// Pixels with a lower HSV saturation are grey and do not vote.
const MIN_SATURATION: f32 = 0.15;
/// Pixels whose brightest channel is below this are near-black and do not vote.
const MIN_VALUE: u8 = 30;
/// Pixels whose darkest channel is above this are near-white and do not vote.
const MAX_MIN_CHANNEL: u8 = 232;
/// Every this many pixels is sampled: a dominant colour does not need every pixel.
const SAMPLE_STEP: usize = 4;
/// Lightest a readable accent may be darkened to: a lower lightness is lifted to this.
const ACCENT_MIN_LIGHTNESS: f32 = 0.65;
/// Most saturated a readable accent may be: a harsher colour is pulled back to this.
const ACCENT_MAX_SATURATION: f32 = 0.9;
/// Fallback when no pixel is saturated enough to vote: the Ember default accent.
pub const FALLBACK_RGB: (u8, u8, u8) = (255, 188, 121);

#[derive(Clone, Copy, Default)]
struct Bin {
    count: u32,
    sat_sum: f32,
    rgb_sum: [u64; 3],
}

impl Bin {
    /// Area first, with only a mild boost for saturation: `count * (0.5 + 0.5 * mean saturation)`.
    fn score(&self) -> f32 {
        if self.count == 0 {
            return 0.0;
        }
        let mean_sat = self.sat_sum / self.count as f32;
        self.count as f32 * (0.5 + 0.5 * mean_sat)
    }

    fn mean_rgb(&self) -> (u8, u8, u8) {
        let n = self.count.max(1) as u64;
        let [r, g, b] = self.rgb_sum.map(|v| (v / n) as u8);
        (r, g, b)
    }
}

/// The average colour of the most common vivid hue, weighted by area. Hue is picked first (summing every lightness
/// band), then the lightness band of that hue with the most area gives the colour. `None` when no pixel votes.
pub fn dominant_rgb(pixels: impl Iterator<Item = [u8; 3]>) -> Option<(u8, u8, u8)> {
    let mut bins = [[Bin::default(); LIGHT_BANDS]; HUE_BINS];
    for [r, g, b] in pixels.step_by(SAMPLE_STEP) {
        let max = r.max(g).max(b);
        let min = r.min(g).min(b);
        if max < MIN_VALUE || min > MAX_MIN_CHANNEL {
            continue;
        }
        let delta = (max - min) as f32;
        let sat = delta / max as f32;
        if sat < MIN_SATURATION {
            continue;
        }
        let hue = hue_degrees(r, g, b, max, delta);
        let hue_bin = ((hue / 360.0 * HUE_BINS as f32) as usize).min(HUE_BINS - 1);
        let lightness = (max as f32 + min as f32) / 510.0;
        let band = ((lightness * LIGHT_BANDS as f32) as usize).min(LIGHT_BANDS - 1);
        let bin = &mut bins[hue_bin][band];
        bin.count += 1;
        bin.sat_sum += sat;
        bin.rgb_sum[0] += r as u64;
        bin.rgb_sum[1] += g as u64;
        bin.rgb_sum[2] += b as u64;
    }
    let hue_scores = bins.map(|bands| bands.iter().map(Bin::score).sum::<f32>());
    let (best_hue, best_score) =
        hue_scores.iter().enumerate().fold(
            (0, 0.0f32),
            |acc, (i, &s)| if s > acc.1 { (i, s) } else { acc },
        );
    if best_score <= 0.0 {
        return None;
    }
    let band = bins[best_hue]
        .iter()
        .copied()
        .reduce(|a, b| if b.score() > a.score() { b } else { a })?;
    Some(band.mean_rgb())
}

/// Hue in degrees [0, 360) for a pixel with the given brightest channel and chroma.
fn hue_degrees(r: u8, g: u8, b: u8, max: u8, delta: f32) -> f32 {
    let (r, g, b) = (r as f32, g as f32, b as f32);
    let max_f = max as f32;
    let h = if max_f == r {
        60.0 * (((g - b) / delta) % 6.0)
    } else if max_f == g {
        60.0 * ((b - r) / delta + 2.0)
    } else {
        60.0 * ((r - g) / delta + 4.0)
    };
    h.rem_euclid(360.0)
}

/// Keeps the hue, lifts lightness to a readable floor and caps saturation. Same clamp as `vx_ui_shell::accent`.
pub fn readable_accent(rgb: (u8, u8, u8)) -> (u8, u8, u8) {
    let (h, s, l) = rgb_to_hsl(rgb.0, rgb.1, rgb.2);
    if l >= ACCENT_MIN_LIGHTNESS && s <= ACCENT_MAX_SATURATION {
        return rgb;
    }
    hsl_to_rgb(h, s.min(ACCENT_MAX_SATURATION), l.max(ACCENT_MIN_LIGHTNESS))
}

fn rgb_to_hsl(r: u8, g: u8, b: u8) -> (f32, f32, f32) {
    let (r, g, b) = (r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0);
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let l = (max + min) / 2.0;
    let d = max - min;
    if d <= 0.0 {
        return (0.0, 0.0, l);
    }
    let s = d / (1.0 - (2.0 * l - 1.0).abs());
    let h = if max == r {
        ((g - b) / d).rem_euclid(6.0)
    } else if max == g {
        (b - r) / d + 2.0
    } else {
        (r - g) / d + 4.0
    };
    (h * 60.0, s, l)
}

fn hsl_to_rgb(h: f32, s: f32, l: f32) -> (u8, u8, u8) {
    let c = (1.0 - (2.0 * l - 1.0).abs()) * s;
    let sector = h.rem_euclid(360.0) / 60.0;
    let x = c * (1.0 - (sector % 2.0 - 1.0).abs());
    let (r1, g1, b1) = match sector as u32 {
        0 => (c, x, 0.0),
        1 => (x, c, 0.0),
        2 => (0.0, c, x),
        3 => (0.0, x, c),
        4 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    let m = l - c / 2.0;
    let to_u8 = |v: f32| ((v + m) * 255.0).round().clamp(0.0, 255.0) as u8;
    (to_u8(r1), to_u8(g1), to_u8(b1))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Deterministic pixels: `share` of `total` take `vivid`, the rest take `rest`.
    fn mixed(total: usize, share_vivid: f32, vivid: [u8; 3], rest: [u8; 3]) -> Vec<[u8; 3]> {
        let vivid_count = (total as f32 * share_vivid) as usize;
        (0..total)
            .map(|i| if i < vivid_count { vivid } else { rest })
            .collect()
    }

    #[test]
    fn ninety_percent_sky_beats_five_percent_saturated_red() {
        // 5 % saturated red roses, 5 % grey clouds, 90 % blue sky with a slight gradient.
        let pixels: Vec<[u8; 3]> = (0..20_000usize)
            .map(|i| {
                if i < 1_000 {
                    [230, 20, 30]
                } else if i < 2_000 {
                    [128, 128, 128]
                } else {
                    [70 + (i % 9) as u8, 130 + (i % 7) as u8, 215]
                }
            })
            .collect();
        let (r, g, b) = dominant_rgb(pixels.into_iter()).expect("a vivid pick");
        assert!(b > r && b > g, "expected blue, got {r} {g} {b}");
        assert!(b > 180, "expected a blue sky tone, got {r} {g} {b}");
    }

    #[test]
    fn mostly_green_image_gives_green() {
        let pixels = mixed(10_000, 0.8, [60, 160, 50], [200, 200, 200]);
        let (r, g, b) = dominant_rgb(pixels.into_iter()).expect("a vivid pick");
        assert!(g > r && g > b, "expected green, got {r} {g} {b}");
    }

    #[test]
    fn grey_and_black_and_white_images_have_no_pick() {
        let pixels = mixed(4_000, 0.5, [10, 10, 10], [250, 250, 250]);
        assert_eq!(dominant_rgb(pixels.into_iter()), None);
        let grey = mixed(4_000, 1.0, [120, 120, 120], [0, 0, 0]);
        assert_eq!(dominant_rgb(grey.into_iter()), None);
    }
}
