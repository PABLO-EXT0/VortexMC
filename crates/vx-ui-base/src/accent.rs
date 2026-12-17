//! Stable, date-seeded accent colors derived from a scene image.

use crate::autotint::{hsl_to_rgb, rgb_to_hsl};

fn luminance(rgb: [f64; 3]) -> f64 {
    let c = rgb.map(|v| {
        let x = v / 255.0;
        if x <= 0.04045 {
            x / 12.92
        } else {
            ((x + 0.055) / 1.055).powf(2.4)
        }
    });
    0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2]
}

fn ratio(a: f64, b: f64) -> f64 {
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

/// Move an RGB color into the narrow luminance range readable as both white-text fill
/// and on dark glass (assumed luminance 0.005), retaining its hue where possible.
pub fn readable(rgb: [u8; 3]) -> [u8; 3] {
    let (h, s, _) = rgb_to_hsl(rgb.map(f64::from));
    let mut best = [0u8; 3];
    let mut best_error = f64::INFINITY;
    for light in 0..=1000 {
        let candidate = hsl_to_rgb(h, s.clamp(0.35, 0.95), light as f64 / 1000.0)
            .map(|v| v.clamp(0.0, 255.0) as u8);
        let lum = luminance(candidate.map(f64::from));
        if ratio(1.0, lum) >= 4.5 && ratio(lum, 0.005) >= 4.5 {
            let error = (lum - 0.18).abs();
            if error < best_error {
                best = candidate;
                best_error = error;
            }
        }
    }
    if best_error.is_finite() {
        best
    } else {
        [84, 125, 150]
    }
}

/// Return a stable pick among the five most populated quantized color buckets.
/// Input is RGBA and is sampled at a bounded interval for large scene images.
pub fn pick(rgba: &[u8], date_seed: i64) -> [u8; 3] {
    let mut buckets = std::collections::BTreeMap::<u32, (u64, [u64; 3])>::new();
    for p in rgba
        .chunks_exact(4)
        .step_by((rgba.len() / 4 / 12000).max(1))
    {
        if p[3] < 128 {
            continue;
        }
        let c = [p[0], p[1], p[2]];
        let max = *c.iter().max().unwrap_or(&0);
        let min = *c.iter().min().unwrap_or(&0);
        if max < 24 || max.saturating_sub(min) < 22 || min > 238 {
            continue;
        }
        let key = ((c[0] >> 4) as u32) << 8 | ((c[1] >> 4) as u32) << 4 | (c[2] >> 4) as u32;
        let entry = buckets.entry(key).or_insert((0, [0; 3]));
        entry.0 += 1;
        for i in 0..3 {
            entry.1[i] += c[i] as u64;
        }
    }
    let mut ranked: Vec<_> = buckets.into_values().collect();
    ranked.sort_by(|a, b| b.0.cmp(&a.0));
    let top = &ranked[..ranked.len().min(5)];
    if top.is_empty() {
        return readable([84, 125, 150]);
    }
    let seed = (date_seed as u64).wrapping_mul(0x9E3779B97F4A7C15);
    let (n, sum) = top[(seed ^ (seed >> 29)) as usize % top.len()];
    readable(sum.map(|v| (v / n) as u8))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn readable_colors_meet_both_contrast_targets() {
        for rgb in [
            [255, 0, 0],
            [20, 200, 80],
            [10, 70, 220],
            [250, 190, 20],
            [90, 90, 90],
        ] {
            let out = readable(rgb).map(f64::from);
            let l = luminance(out);
            assert!(ratio(1.0, l) >= 4.5);
            assert!(ratio(l, 0.005) >= 4.5);
        }
    }

    #[test]
    fn same_date_has_same_pick() {
        let pixels = [230, 40, 20, 255, 20, 160, 80, 255, 40, 80, 220, 255].repeat(50);
        assert_eq!(pick(&pixels, 2461000), pick(&pixels, 2461000));
    }
}
