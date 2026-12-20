//! Wallpaper accent for the Home swatches and the matched accent. Same rules as `vx_ui_skin::wallpaper::accent`
//! (dominant vivid hue by area, then the readable clamp of `vx_ui_shell::accent`), so both sides agree.
//! Kept here as a copy: vx-home must not depend on the Slint skin crate.

const FALLBACK_RGB: (u8, u8, u8) = (255, 188, 121);
const HUE_BINS: usize = 30;
const LIGHT_BANDS: usize = 3;
const MIN_SATURATION: f32 = 0.15;
const MIN_VALUE: u8 = 30;
const MAX_MIN_CHANNEL: u8 = 232;
const SAMPLE_STEP: usize = 4;
const ACCENT_MIN_LIGHTNESS: f32 = 0.65;
const ACCENT_MAX_SATURATION: f32 = 0.9;

#[derive(Clone, Copy, Default)]
struct Bin {
    count: u32,
    sat_sum: f32,
    rgb_sum: [u64; 3],
}

impl Bin {
    fn score(&self) -> f32 {
        if self.count == 0 {
            return 0.0;
        }
        self.count as f32 * (0.5 + 0.5 * self.sat_sum / self.count as f32)
    }

    fn mean_rgb(&self) -> (u8, u8, u8) {
        let n = self.count.max(1) as u64;
        let [r, g, b] = self.rgb_sum.map(|v| (v / n) as u8);
        (r, g, b)
    }
}

/// Dominant vivid colour as `#RRGGBB`, readable as an accent fill.
pub(super) fn accent_from_pixels(image: &image::RgbImage) -> String {
    let (r, g, b) = dominant_rgb(image.pixels().map(|p| p.0)).unwrap_or(FALLBACK_RGB);
    let (r, g, b) = readable_accent((r, g, b));
    format!("#{r:02X}{g:02X}{b:02X}")
}

fn dominant_rgb(pixels: impl Iterator<Item = [u8; 3]>) -> Option<(u8, u8, u8)> {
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
        let (rf, gf, bf) = (r as f32, g as f32, b as f32);
        let hue = if max == r {
            60.0 * (((gf - bf) / delta) % 6.0)
        } else if max == g {
            60.0 * ((bf - rf) / delta + 2.0)
        } else {
            60.0 * ((rf - gf) / delta + 4.0)
        }
        .rem_euclid(360.0);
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

/// Same clamp as `vx_ui_shell::accent::readable_accent`: keeps the hue, lifts lightness, caps saturation.
fn readable_accent(rgb: (u8, u8, u8)) -> (u8, u8, u8) {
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

    fn is_blue(hex: &str) -> bool {
        let v = |i: usize| u8::from_str_radix(&hex[i..i + 2], 16).unwrap();
        let (r, g, b) = (v(1), v(3), v(5));
        b > r && b > g
    }

    #[test]
    fn blue_sky_with_a_few_red_roses_gives_a_blue_swatch() {
        let mut image = image::RgbImage::from_pixel(100, 100, image::Rgb([70, 130, 215]));
        for y in 0..100 {
            for x in 0..5 {
                image.put_pixel(x, y, image::Rgb([230, 20, 30]));
            }
        }
        for y in 0..100 {
            for x in 5..10 {
                image.put_pixel(x, y, image::Rgb([128, 128, 128]));
            }
        }
        let hex = accent_from_pixels(&image);
        assert!(is_blue(&hex), "{hex}");
    }

    #[test]
    fn mostly_green_image_gives_a_green_swatch() {
        let image = image::RgbImage::from_pixel(64, 64, image::Rgb([60, 160, 50]));
        let hex = accent_from_pixels(&image);
        let (r, g, b) = (
            u8::from_str_radix(&hex[1..3], 16).unwrap(),
            u8::from_str_radix(&hex[3..5], 16).unwrap(),
            u8::from_str_radix(&hex[5..7], 16).unwrap(),
        );
        assert!(g > r && g > b, "{hex}");
    }

    #[test]
    fn grey_image_falls_back_to_the_amber_default() {
        let image = image::RgbImage::from_pixel(8, 8, image::Rgb([120, 120, 120]));
        let hex = accent_from_pixels(&image);
        let r = u8::from_str_radix(&hex[1..3], 16).unwrap();
        let b = u8::from_str_radix(&hex[5..7], 16).unwrap();
        assert!(r > 200 && r > b, "{hex}");
    }
}
